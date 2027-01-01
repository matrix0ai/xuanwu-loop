//! User commands on tasks (RFC 0009 / 0013). The loop itself is in `watch`.

use serde::Deserialize;
use tauri::{AppHandle, Emitter, Runtime};

use crate::ai_driver_log;
use crate::windows;
use crate::AIDriverMsg;
use task_file::TaskRecord;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskMutationInput {
    pub cwd: String,
    pub task_id: String,
}

pub fn emit_tasks_updated<R: Runtime>(app: &AppHandle<R>, cwd: &str, tasks: &[TaskRecord]) {
    let Ok(json) = serde_json::to_string(tasks) else {
        return;
    };
    let _ = app.emit_to(
        windows::label_for(cwd).as_str(),
        "workspace_tasks_updated",
        serde_json::json!({ "cwd": cwd, "tasksJson": json }),
    );
}

pub fn log<R: Runtime>(app: &AppHandle<R>, cwd: &str, task_id: &str, action: &str, thought: String) {
    ai_driver_log::record_and_emit(
        app,
        AIDriverMsg {
            session_id: windows::label_for(cwd),
            thought,
            action: action.to_string(),
            backend: None,
            auto_replied: None,
            task_id: Some(task_id.to_string()),
            phase: Some("loop".to_string()),
            at: None,
        },
    );
}

/// Change one task, save, and tell the project window.
pub fn change_task<R: Runtime>(
    app: &AppHandle<R>,
    cwd: &str,
    task_id: &str,
    change: impl FnOnce(&mut TaskRecord) -> Result<(), String>,
) -> Result<(), String> {
    let ((), tasks) = task_file::update(cwd, |tasks| {
        let task = tasks
            .iter_mut()
            .find(|t| t.id == task_id)
            .ok_or_else(|| format!("no such task: {task_id}"))?;
        change(task)
    })?;
    emit_tasks_updated(app, cwd, &tasks);
    Ok(())
}

#[tauri::command]
pub async fn task_mark_done<R: Runtime>(
    app: AppHandle<R>,
    input: TaskMutationInput,
) -> Result<(), String> {
    change_task(&app, &input.cwd, &input.task_id, |t| {
        if t.status != task_file::RUNNING && t.status != task_file::BLOCKED {
            return Err("only a running or blocked task can be marked done".to_string());
        }
        t.finish();
        Ok(())
    })?;
    log(&app, &input.cwd, &input.task_id, "TASK_DONE", "marked done by the user".into());
    Ok(())
}

#[tauri::command]
pub async fn task_mark_cancelled<R: Runtime>(
    app: AppHandle<R>,
    input: TaskMutationInput,
) -> Result<(), String> {
    change_task(&app, &input.cwd, &input.task_id, |t| {
        if t.status == task_file::DONE {
            return Err("the task is already done".to_string());
        }
        t.status = task_file::CANCELLED.to_string();
        Ok(())
    })?;
    log(&app, &input.cwd, &input.task_id, "TASK_CANCELLED", "cancelled by the user".into());
    Ok(())
}

#[tauri::command]
pub async fn task_continue<R: Runtime>(
    app: AppHandle<R>,
    input: TaskMutationInput,
) -> Result<(), String> {
    change_task(&app, &input.cwd, &input.task_id, TaskRecord::resume)?;
    log(&app, &input.cwd, &input.task_id, "TASK_CONTINUE", "continued by the user".into());
    Ok(())
}
