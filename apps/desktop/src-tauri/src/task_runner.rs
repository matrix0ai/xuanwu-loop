//! RFC 0009：空闲时从 FIFO 取出 `queued` 任务 → `P-REFINE` → 注入 PTY。

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::Path;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Runtime};

/// Tauri `invoke` 负载（camelCase 与前端一致）。
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskMutationInput {
    pub cwd: String,
    pub task_id: String,
}

use crate::ai_driver;
use crate::ai_driver_log;
use crate::workspace_settings::{self, WorkspaceSettingsSnapshot};
use crate::AIDriverMsg;
use crate::SessionManager;

/// 与前端 `Task` / `task.toml` 对齐（RFC 0009）。
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TaskRecord {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// RFC 0011 Phase B：工作区相对路径，供 P-REFINE 额外上下文。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub references: Vec<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enqueued_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_started_at: Option<String>,
}

/// `task.toml` 根：`toml` crate 不能序列化根为裸 `Vec`（`UnsupportedType`），故用 `tasks` 键包装。
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TaskTomlFile {
    #[serde(default)]
    pub tasks: Vec<TaskRecord>,
}

static TASK_QUEUE_BUSY: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

/// 避免「无 PTY」时每帧保存都刷屏。
static WAIT_PTY_LAST_EMIT: LazyLock<Mutex<HashMap<String, Instant>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const WINDOW_LABEL_MAIN: &str = "main";
const WAIT_PTY_THROTTLE: Duration = Duration::from_secs(8);

/// PTY 未注册时给用户可看见的说明（此前完全静默，易被误认为「没支持跑任务」）。
fn maybe_emit_wait_pty<R: Runtime>(app: &AppHandle<R>, cwd: &str) {
    let now = Instant::now();
    let mut map = match WAIT_PTY_LAST_EMIT.lock() {
        Ok(m) => m,
        Err(_) => return,
    };
    if let Some(t) = map.get(cwd) {
        if now.duration_since(*t) < WAIT_PTY_THROTTLE {
            return;
        }
    }
    map.insert(cwd.to_string(), now);
    drop(map);

    ai_driver_log::record_and_emit(
        app,
        AIDriverMsg {
            session_id: WINDOW_LABEL_MAIN.to_string(),
            thought:
                "终端 PTY 尚未就绪：任务仍为排队，shell 启动后会自动重试；也可手动点「Retry queue」。"
                    .to_string(),
            action: "TASK_QUEUE_WAIT_PTY".to_string(),
            backend: None,
            auto_replied: None,
            task_id: None,
            phase: Some("queue".to_string()),
        },
    );
}

/// 优先与 `spawn_session` 注册的 **`main`** 窗一致；否则取任意已存在 PTY（字典序），避免多窗或竞态下找不到会话。
fn resolve_pty_session_label(sessions: &SessionManager) -> Option<String> {
    let map = sessions.sessions.lock().ok()?;
    if map.contains_key(WINDOW_LABEL_MAIN) {
        return Some(WINDOW_LABEL_MAIN.to_string());
    }
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();
    keys.into_iter().next()
}

/// 从磁盘加载任务列表（与 `get_workspace_data` 相同解析路径）。
pub fn load_tasks(cwd: &str) -> Result<Vec<TaskRecord>, String> {
    let t_file = Path::new(cwd).join(".xuanwu").join("task.toml");
    if !t_file.exists() {
        return Ok(vec![]);
    }
    let raw = std::fs::read_to_string(&t_file).map_err(|e| e.to_string())?;
    if raw.trim().is_empty() {
        return Ok(vec![]);
    }
    let file: TaskTomlFile = toml::from_str(&raw).map_err(|e| e.to_string())?;
    Ok(file.tasks)
}

/// 将任务写回 `task.toml`（与 `save_workspace_data` 一致）。
pub fn save_tasks(cwd: &str, tasks: &[TaskRecord]) -> Result<(), String> {
    let x_dir = Path::new(cwd).join(".xuanwu");
    std::fs::create_dir_all(&x_dir).map_err(|e| e.to_string())?;
    let t_file = x_dir.join("task.toml");
    let file = TaskTomlFile {
        tasks: tasks.to_vec(),
    };
    let toml_content = toml::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(t_file, toml_content).map_err(|e| e.to_string())
}

/// 至多保留一个 `running`：多余的改回 `queued`（按数组顺序保留第一个）。
fn normalize_running_tasks(tasks: &mut [TaskRecord]) {
    let mut seen_running = false;
    for t in tasks.iter_mut() {
        if t.status == "running" {
            if seen_running {
                t.status = "queued".to_string();
            } else {
                seen_running = true;
            }
        }
    }
}

fn emit_tasks_updated<R: Runtime>(app: &AppHandle<R>, cwd: &str, tasks: &[TaskRecord]) {
    let json = match serde_json::to_string(tasks) {
        Ok(j) => j,
        Err(_) => return,
    };
    let _ = app.emit(
        "workspace_tasks_updated",
        serde_json::json!({ "cwd": cwd, "tasksJson": json }),
    );
}

/// 若当前工作区无 `running` 且有 `queued`，则启动一次异步 runner（精炼 + 注入）。
pub fn spawn_dispatch_if_idle<R: Runtime>(app: AppHandle<R>, sessions: SessionManager, cwd: String) {
    let cwd_trim = cwd.trim().to_string();
    if cwd_trim.is_empty() {
        return;
    }
    tauri::async_runtime::spawn(async move {
        dispatch_if_idle(app, sessions, cwd_trim).await;
    });
}

async fn dispatch_if_idle<R: Runtime>(app: AppHandle<R>, sessions: SessionManager, cwd: String) {
    {
        let mut busy = TASK_QUEUE_BUSY.lock().unwrap();
        if busy.contains(&cwd) {
            return;
        }
        busy.insert(cwd.clone());
    }

    match run_once(&app, &sessions, &cwd).await {
        Ok(()) => {}
        Err(e) => {
            ai_driver_log::record_and_emit(
                &app,
                AIDriverMsg {
                    session_id: WINDOW_LABEL_MAIN.to_string(),
                    thought: e,
                    action: "TASK_RUNNER_ERROR".to_string(),
                    backend: None,
                    auto_replied: None,
                    task_id: None,
                    phase: Some("queue".to_string()),
                },
            );
        }
    }

    let mut busy = TASK_QUEUE_BUSY.lock().unwrap();
    busy.remove(&cwd);
}

async fn run_once<R: Runtime>(
    app: &AppHandle<R>,
    sessions: &SessionManager,
    cwd: &str,
) -> Result<(), String> {
    let mut tasks = load_tasks(cwd)?;
    normalize_running_tasks(&mut tasks);

    if tasks.iter().any(|t| t.status == "running") {
        return Ok(());
    }

    let head_idx = tasks.iter().position(|t| t.status == "queued");
    let Some(idx) = head_idx else {
        return Ok(());
    };

    // PTY 未就绪时不改状态：保持 queued，终端 spawn 后会 `try_run_task_queue`。
    let Some(window_label) = resolve_pty_session_label(sessions) else {
        maybe_emit_wait_pty(app, cwd);
        return Ok(());
    };

    let snap = workspace_settings::read_settings_snapshot(cwd).unwrap_or_else(|_| {
        WorkspaceSettingsSnapshot {
            preferred_cli: "auto".to_string(),
            llm_provider: "auto".to_string(),
            settings_exists: false,
            effective_preferred_cli: "auto".to_string(),
            effective_llm_provider: "auto".to_string(),
            cli_env_override_active: false,
            llm_env_override_active: false,
        }
    });
    let llm = snap.effective_llm_provider;

    tasks[idx].status = "running".to_string();
    tasks[idx].run_started_at = Some(chrono::Utc::now().to_rfc3339());
    save_tasks(cwd, &tasks)?;
    emit_tasks_updated(app, cwd, &tasks);

    let task = tasks[idx].clone();
    let task_id = task.id.clone();

    ai_driver_log::record_and_emit(
        app,
        AIDriverMsg {
            session_id: window_label.clone(),
            thought: format!("任务「{}」正在精炼…", task.title),
            action: "TASK_REFINE_PENDING".to_string(),
            backend: None,
            auto_replied: None,
            task_id: Some(task_id.clone()),
            phase: Some("refine".to_string()),
        },
    );

    let refine = ai_driver::run_task_refine(&llm, &task.title, &task.notes, cwd, &task.references).await;

    match refine {
        Ok(outcome) => {
            ai_driver_log::record_and_emit(
                app,
                AIDriverMsg {
                    session_id: window_label.clone(),
                    thought: format!(
                        "{} — {}",
                        outcome.rationale,
                        preview_backend(&outcome.backend)
                    ),
                    action: "TASK_REFINE_OK".to_string(),
                    backend: Some(outcome.backend.clone()),
                    auto_replied: None,
                    task_id: Some(task_id.clone()),
                    phase: Some("refine".to_string()),
                },
            );

            let map = sessions.sessions.lock().map_err(|e| e.to_string())?;
            let Some(sess_arc) = map.get(window_label.as_str()) else {
                drop(map);
                cancel_task_at_index(
                    &mut tasks,
                    idx,
                    cwd,
                    app,
                    window_label.as_str(),
                    "精炼完成后 PTY 会话不可用，无法注入",
                )?;
                return Ok(());
            };

            let mut wrote: usize = 0;
            {
                let mut s = sess_arc.lock().map_err(|e| e.to_string())?;
                for line in &outcome.lines {
                    if line.trim().is_empty() {
                        continue;
                    }
                    let chunk = format!("{}\n", line);
                    wrote = wrote.saturating_add(chunk.len());
                    s.writer
                        .write_all(chunk.as_bytes())
                        .map_err(|e| e.to_string())?;
                    s.writer.flush().map_err(|e| e.to_string())?;
                }
            }

            ai_driver_log::record_and_emit(
                app,
                AIDriverMsg {
                    session_id: window_label.clone(),
                    thought: format!("已注入 {} 字节到终端", wrote),
                    action: "TASK_INJECT".to_string(),
                    backend: Some(outcome.backend),
                    auto_replied: None,
                    task_id: Some(task_id),
                    phase: Some("inject".to_string()),
                },
            );
        }
        Err(e) => {
            let is_parse = e.contains("解析 refine JSON") || e.contains("无法在模型输出");
            let action = if is_parse {
                "TASK_REFINE_PARSE_ERROR"
            } else {
                "TASK_REFINE_LLM_ERROR"
            };
            ai_driver_log::record_and_emit(
                app,
                AIDriverMsg {
                    session_id: window_label.clone(),
                    thought: e.clone(),
                    action: action.to_string(),
                    backend: None,
                    auto_replied: None,
                    task_id: Some(task_id.clone()),
                    phase: Some("refine".to_string()),
                },
            );
            cancel_task_at_index(
                &mut tasks,
                idx,
                cwd,
                app,
                window_label.as_str(),
                &format!("精炼失败: {e}"),
            )?;
        }
    }

    Ok(())
}

fn preview_backend(b: &str) -> String {
    format!("后端 {b}")
}

fn cancel_task_at_index<R: Runtime>(
    tasks: &mut Vec<TaskRecord>,
    idx: usize,
    cwd: &str,
    app: &AppHandle<R>,
    window_label: &str,
    reason: &str,
) -> Result<(), String> {
    if idx < tasks.len() {
        tasks[idx].status = "cancelled".to_string();
        save_tasks(cwd, tasks)?;
        emit_tasks_updated(app, cwd, tasks);
        ai_driver_log::record_and_emit(
            app,
            AIDriverMsg {
                session_id: window_label.to_string(),
                thought: reason.to_string(),
                action: "TASK_CANCELLED".to_string(),
                backend: None,
                auto_replied: None,
                task_id: Some(tasks[idx].id.clone()),
                phase: Some("cancel".to_string()),
            },
        );
    }
    Ok(())
}

/// 供 Tauri 命令显式触发（例如 PTY 就绪后）。
#[tauri::command]
pub async fn try_run_task_queue<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, SessionManager>,
    cwd: String,
) -> Result<(), String> {
    spawn_dispatch_if_idle(app, state.inner().clone(), cwd);
    Ok(())
}

/// 用户将 **running** 任务标为 **done**（RFC 0009：`TASK_DONE` 遥测 + 触发下一队列）。
#[tauri::command]
pub async fn task_mark_done<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, SessionManager>,
    input: TaskMutationInput,
) -> Result<(), String> {
    task_mark_done_impl(&app, &input.cwd, &input.task_id)?;
    spawn_dispatch_if_idle(app.clone(), state.inner().clone(), input.cwd);
    Ok(())
}

fn task_mark_done_impl<R: Runtime>(
    app: &AppHandle<R>,
    cwd: &str,
    task_id: &str,
) -> Result<(), String> {
    let mut tasks = load_tasks(cwd)?;
    let idx = tasks
        .iter()
        .position(|t| t.id == task_id)
        .ok_or_else(|| format!("找不到任务: {task_id}"))?;
    if tasks[idx].status != "running" {
        return Err("只能将 running 状态的任务标为完成".to_string());
    }
    tasks[idx].status = "done".to_string();
    save_tasks(cwd, &tasks)?;
    emit_tasks_updated(app, cwd, &tasks);
    let title = tasks[idx].title.clone();
    ai_driver_log::record_and_emit(
        app,
        AIDriverMsg {
            session_id: WINDOW_LABEL_MAIN.to_string(),
            thought: format!("任务「{title}」已标记完成（用户）"),
            action: "TASK_DONE".to_string(),
            backend: None,
            auto_replied: None,
            task_id: Some(task_id.to_string()),
            phase: Some("done".to_string()),
        },
    );
    Ok(())
}

/// 用户取消 **queued** 或 **running** 任务（`TASK_CANCELLED`，与 runner 失败区分见 `thought`）。
#[tauri::command]
pub async fn task_mark_cancelled<R: Runtime>(
    app: AppHandle<R>,
    state: tauri::State<'_, SessionManager>,
    input: TaskMutationInput,
) -> Result<(), String> {
    task_mark_cancelled_impl(&app, &input.cwd, &input.task_id)?;
    spawn_dispatch_if_idle(app.clone(), state.inner().clone(), input.cwd);
    Ok(())
}

fn task_mark_cancelled_impl<R: Runtime>(
    app: &AppHandle<R>,
    cwd: &str,
    task_id: &str,
) -> Result<(), String> {
    let mut tasks = load_tasks(cwd)?;
    let idx = tasks
        .iter()
        .position(|t| t.id == task_id)
        .ok_or_else(|| format!("找不到任务: {task_id}"))?;
    if tasks[idx].status != "queued" && tasks[idx].status != "running" {
        return Err("只能取消 queued 或 running 的任务".to_string());
    }
    tasks[idx].status = "cancelled".to_string();
    save_tasks(cwd, &tasks)?;
    emit_tasks_updated(app, cwd, &tasks);
    ai_driver_log::record_and_emit(
        app,
        AIDriverMsg {
            session_id: WINDOW_LABEL_MAIN.to_string(),
            thought: "用户取消任务".to_string(),
            action: "TASK_CANCELLED".to_string(),
            backend: None,
            auto_replied: None,
            task_id: Some(task_id.to_string()),
            phase: Some("cancel".to_string()),
        },
    );
    Ok(())
}

#[cfg(test)]
mod task_toml_shape_tests {
    use super::TaskRecord;
    use serde_json::json;

    /// `TaskTomlFile` 为磁盘唯一合法根形状，与 `save_tasks` / `load_tasks` / `save_workspace_data` 一致。
    #[test]
    fn task_toml_file_roundtrip_matches_disk_format() {
        use super::TaskTomlFile;

        let rec = TaskRecord {
            id: "a".into(),
            title: "t".into(),
            notes: "n".into(),
            references: vec!["x.rs".into()],
            status: "queued".into(),
            enqueued_at: Some("2026-01-01T00:00:00Z".into()),
            run_started_at: None,
        };
        let file = TaskTomlFile { tasks: vec![rec] };
        let s = toml::to_string_pretty(&file).expect("TaskTomlFile -> toml");
        let back: TaskTomlFile = toml::from_str(&s).expect("toml -> TaskTomlFile");
        assert_eq!(back.tasks.len(), 1);
        assert_eq!(back.tasks[0].id, "a");
        assert_eq!(back.tasks[0].references, vec!["x.rs".to_string()]);
    }

    /// `serde_json::Value` 常含 `null`，`toml` 无法序列化 —— 旧 `save_workspace_data` 路径因此可能写盘失败。
    #[test]
    fn serde_json_value_with_null_not_toml_serializable() {
        let j = json!([{"id": "a", "title": "t", "notes": "", "references": [], "status": "queued", "enqueuedAt": null, "runStartedAt": null}]);
        assert!(toml::to_string_pretty(&j).is_err());
    }
}
