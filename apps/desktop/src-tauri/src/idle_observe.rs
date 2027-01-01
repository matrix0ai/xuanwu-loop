//! RFC 0005 / 0010：可选空闲观测 —— `OBSERVE_HEARTBEAT` 仅日志；可选与 **`P-MONITOR`** 联用（不向 PTY 注入）。
//!
//! - **`XUANWU_AI_DRIVER_IDLE_HEARTBEAT_SECS`**：正整数秒则启用后台线程。
//! - **`XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT`**：与上一项同时生效时，每次 tick 对**每个**有非空缓冲的 PTY 各调用一次 **P-MONITOR**（多窗口并行观测）。

use tauri::{AppHandle, Runtime};

use crate::ai_driver;
use crate::ai_driver_log;
use crate::mcp_http;
use crate::workspace_settings;
use crate::AIDriverMsg;
use crate::SessionManager;

/// 与文档及运维约定一致的环境变量名。
pub const ENV_IDLE_HEARTBEAT_SECS: &str = "XUANWU_AI_DRIVER_IDLE_HEARTBEAT_SECS";
/// 非空且为真值时，在空闲心跳间隔上调用 **P-MONITOR**（仍依赖 `IDLE_HEARTBEAT_SECS`）。
pub const ENV_MONITOR_ON_HEARTBEAT: &str = "XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT";

fn env_truthy(raw: Result<String, std::env::VarError>) -> bool {
    match raw {
        Ok(s) => {
            let t = s.trim().to_lowercase();
            matches!(t.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    }
}

/// 取字典序第一个会话标签（用于无缓冲时的提示归属）。
fn first_session_label(sessions: &SessionManager) -> Option<String> {
    let map = sessions.sessions.lock().ok()?;
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();
    keys.into_iter().next()
}

/// 所有有非空 UTF-8 尾部的会话（字典序标签；与 MCP 预览一致的字数上限）。
fn all_session_tails(sessions: &SessionManager) -> Vec<(String, String)> {
    let Ok(map) = sessions.sessions.lock() else {
        return Vec::new();
    };
    let mut keys: Vec<String> = map.keys().cloned().collect();
    keys.sort();
    let mut out = Vec::new();
    for label in keys {
        if let Some(sess_arc) = map.get(&label) {
            if let Ok(sess) = sess_arc.lock() {
                let tail = mcp_http::tail_preview_utf8(&sess.buffer, 4000);
                if !tail.trim().is_empty() {
                    out.push((label, tail));
                }
            }
        }
    }
    out
}

/// 后台线程：周期 `record_and_emit`；可选 **P-MONITOR**（RFC 0010）。
pub fn spawn_idle_heartbeat_if_enabled<R: Runtime>(app: AppHandle<R>, sessions: SessionManager) {
    let interval = match std::env::var(ENV_IDLE_HEARTBEAT_SECS) {
        Ok(s) => match s.trim().parse::<u64>() {
            Ok(n) if n > 0 => n,
            _ => return,
        },
        Err(_) => return,
    };

    let monitor_on = env_truthy(std::env::var(ENV_MONITOR_ON_HEARTBEAT));

    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(interval));
        if monitor_on {
            let rows = all_session_tails(&sessions);
            let llm = workspace_settings::read_settings_snapshot(".")
                .map(|s| s.effective_llm_provider)
                .unwrap_or_else(|_| "auto".to_string());
            if rows.is_empty() {
                let sid = first_session_label(&sessions).unwrap_or_else(|| "idle".to_string());
                ai_driver_log::record_and_emit(
                    &app,
                    AIDriverMsg {
                        session_id: sid,
                        thought: "P-MONITOR：无可用 PTY 缓冲或缓冲为空，跳过 LLM".to_string(),
                        action: "MONITOR_SKIP_EMPTY".to_string(),
                        backend: None,
                        auto_replied: None,
                        task_id: None,
                        phase: Some("observe".to_string()),
                        at: None,
                    },
                );
            } else {
                for (label, tail) in rows {
                    let digest = ai_driver_log::recent_digest_for_session(
                        &label,
                        ai_driver_log::MONITOR_DIGEST_MAX_LINES,
                    );
                    let digest_opt = if digest.trim().is_empty() {
                        None
                    } else {
                        Some(digest)
                    };
                    let outcome = tauri::async_runtime::block_on(ai_driver::run_monitor_check(
                        &llm,
                        &tail,
                        digest_opt,
                    ));
                    let phase_row = outcome
                        .phase
                        .clone()
                        .or_else(|| Some("orient".to_string()));
                    ai_driver_log::record_and_emit(
                        &app,
                        AIDriverMsg {
                            session_id: label,
                            thought: outcome.thought,
                            action: outcome.action,
                            backend: outcome.backend,
                            auto_replied: None,
                            task_id: None,
                            phase: phase_row,
                            at: None,
                        },
                    );
                }
            }
        } else {
            ai_driver_log::record_and_emit(
                &app,
                AIDriverMsg {
                    session_id: "main".to_string(),
                    thought: format!("空闲观测心跳（间隔 {interval}s，仅日志）"),
                    action: "OBSERVE_HEARTBEAT".to_string(),
                    backend: None,
                    auto_replied: None,
                    task_id: None,
                    phase: Some("observe".to_string()),
                    at: None,
                },
            );
        }
    });
}
