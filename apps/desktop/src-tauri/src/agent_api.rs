//! RFC 0018: task routes for other agents, on the localhost bridge.
//! There is deliberately no route that approves or unblocks a task.

use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use task_file::TaskRecord;

use crate::{ai_driver_log, windows, AIDriverMsg};

/// Called after a write: show the change. The flag asks to open the project window.
pub type OnChange = Arc<dyn Fn(&str, &[TaskRecord], bool) + Send + Sync>;

#[derive(Clone)]
pub struct AgentApi {
    pub token: String,
    pub on_change: OnChange,
}

type ApiError = (StatusCode, String);

fn authorize(api: &AgentApi, headers: &HeaderMap) -> Result<(), ApiError> {
    let ok = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| t == api.token);
    ok.then_some(())
        .ok_or((StatusCode::UNAUTHORIZED, "missing or wrong token".into()))
}

/// Only repos the user has already opened.
fn known(repo: &str) -> Result<String, ApiError> {
    windows::registered(repo)
        .ok_or((StatusCode::NOT_FOUND, format!("not in the repo list: {repo}")))
}

fn failed(e: String) -> ApiError {
    (StatusCode::BAD_REQUEST, e)
}

#[derive(Serialize)]
struct Project {
    path: String,
    statuses: Vec<String>,
}

async fn projects(
    State(api): State<AgentApi>,
    headers: HeaderMap,
) -> Result<Json<Vec<Project>>, ApiError> {
    authorize(&api, &headers)?;
    let repos = windows::repos().map_err(failed)?;
    Ok(Json(
        repos
            .into_iter()
            .map(|path| {
                let statuses = task_file::load(&path)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|t| t.status)
                    .collect();
                Project { path, statuses }
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskQuery {
    repo: String,
    #[serde(default)]
    task_id: String,
}

async fn list_tasks(
    State(api): State<AgentApi>,
    headers: HeaderMap,
    Query(q): Query<TaskQuery>,
) -> Result<Json<Vec<TaskRecord>>, ApiError> {
    authorize(&api, &headers)?;
    task_file::load(&known(&q.repo)?).map(Json).map_err(failed)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewTask {
    repo: String,
    title: String,
    #[serde(default)]
    notes: String,
    max_turns: Option<u32>,
    every: Option<String>,
}

fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn random_token() -> Result<String, String> {
    new_id()
}

async fn add_task(
    State(api): State<AgentApi>,
    headers: HeaderMap,
    Json(new): Json<NewTask>,
) -> Result<Json<TaskRecord>, ApiError> {
    authorize(&api, &headers)?;
    let repo = known(&new.repo)?;
    if new.title.trim().is_empty() {
        return Err(failed("title is empty".into()));
    }
    if new.every.as_deref().is_some_and(|e| task_file::parse_every(e).is_none()) {
        return Err(failed("every must be like 30m, 2h or 1d".into()));
    }
    let task = TaskRecord {
        id: new_id().map_err(failed)?,
        title: new.title.trim().to_string(),
        notes: new.notes,
        status: task_file::QUEUED.to_string(),
        enqueued_at: Some(chrono::Utc::now().to_rfc3339()),
        max_turns: new.max_turns.map(|n| n.max(1)),
        source: Some("mcp".to_string()),
        // A schedule waits for the user's confirmation in the app.
        every_pending: new.every,
        ..Default::default()
    };
    let (added, tasks) = task_file::update(&repo, |tasks| {
        tasks.push(task.clone());
        Ok(task)
    })
    .map_err(failed)?;
    (api.on_change)(&repo, &tasks, true);
    Ok(Json(added))
}

async fn cancel_task(
    State(api): State<AgentApi>,
    headers: HeaderMap,
    Json(q): Json<TaskQuery>,
) -> Result<Json<TaskRecord>, ApiError> {
    authorize(&api, &headers)?;
    let repo = known(&q.repo)?;
    let (task, tasks) = task_file::update(&repo, |tasks| {
        let task = tasks
            .iter_mut()
            .find(|t| t.id == q.task_id)
            .ok_or("no such task")?;
        // A blocked task is the user's to handle.
        if task.status != task_file::QUEUED && task.status != task_file::RUNNING {
            return Err(format!("cannot cancel a {} task", task.status));
        }
        task.status = task_file::CANCELLED.to_string();
        Ok(task.clone())
    })
    .map_err(failed)?;
    (api.on_change)(&repo, &tasks, false);
    Ok(Json(task))
}

async fn task_log(
    State(api): State<AgentApi>,
    headers: HeaderMap,
    Query(q): Query<TaskQuery>,
) -> Result<Json<Vec<AIDriverMsg>>, ApiError> {
    authorize(&api, &headers)?;
    let label = windows::label_for(&known(&q.repo)?);
    Ok(Json(
        ai_driver_log::snapshot()
            .into_iter()
            .filter(|m| m.session_id == label && m.task_id.as_deref() == Some(q.task_id.as_str()))
            .collect(),
    ))
}

pub fn routes(api: AgentApi) -> Router {
    Router::new()
        .route("/v1/projects", get(projects))
        .route("/v1/tasks", get(list_tasks).post(add_task))
        .route("/v1/tasks/cancel", post(cancel_task))
        .route("/v1/task_log", get(task_log))
        .with_state(api)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_token_and_a_known_repo_are_required() {
        let api = AgentApi {
            token: "secret".into(),
            on_change: Arc::new(|_, _, _| panic!("nothing may be written")),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, routes(api)).await });
        let client = reqwest::Client::new();
        let body = serde_json::json!({ "repo": "/nowhere/unknown", "title": "t" });
        let post = || client.post(format!("{base}/v1/tasks")).json(&body);
        assert_eq!(post().send().await.unwrap().status(), 401);
        assert_eq!(post().bearer_auth("wrong").send().await.unwrap().status(), 401);
        assert_eq!(post().bearer_auth("secret").send().await.unwrap().status(), 404);
    }
}
