//! 内存中保留最近若干条 `ai_driver_msg`，供 `get_ai_driver_state` / MCP / HTTP 查询（RFC 0003）。

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};

use tauri::{AppHandle, Emitter, Runtime};

use crate::AIDriverMsg;

/// 环形缓冲上限（条）。
pub(crate) const MAX_ENTRIES: usize = 200;

/// `P-MONITOR` 附带的同会话日志条数上限。
pub const MONITOR_DIGEST_MAX_LINES: usize = 12;
/// 单条 `thought` 写入 digest 时的字符上限。
pub const MONITOR_DIGEST_THOUGHT_MAX: usize = 160;

fn truncate_for_digest(s: &str, max_chars: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max_chars {
        return t.to_string();
    }
    t.chars().take(max_chars).collect::<String>() + "…"
}

/// 供 **P-MONITOR**：同一 `session_id` 下最近若干条 `ai_driver_msg` 的紧凑多行文本（可能为空）。
pub fn recent_digest_for_session(session_id: &str, max_lines: usize) -> String {
    let snap = snapshot();
    let matched: Vec<&AIDriverMsg> = snap.iter().filter(|m| m.session_id == session_id).collect();
    let start = matched.len().saturating_sub(max_lines);
    matched[start..]
        .iter()
        .map(|m| {
            let th = truncate_for_digest(&m.thought, MONITOR_DIGEST_THOUGHT_MAX);
            let ph = m.phase.as_deref().unwrap_or("-");
            let tid = m
                .task_id
                .as_deref()
                .map(|s| s.chars().take(8).collect::<String>())
                .unwrap_or_else(|| "-".to_string());
            format!("[{}] {} | phase={} | task={}", m.action, th, ph, tid)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

static RING: LazyLock<Mutex<VecDeque<AIDriverMsg>>> =
    LazyLock::new(|| Mutex::new(VecDeque::with_capacity(MAX_ENTRIES)));

/// 写入缓冲并广播到前端（与历史 `emit("ai_driver_msg", …)` 行为一致）。
pub fn record_and_emit<R: Runtime>(app: &AppHandle<R>, mut msg: AIDriverMsg) {
    msg.at = Some(chrono::Utc::now().timestamp_millis());
    if let Ok(mut q) = RING.lock() {
        q.push_back(msg.clone());
        while q.len() > MAX_ENTRIES {
            q.pop_front();
        }
    }
    let _ = app.emit_to(msg.session_id.clone().as_str(), "ai_driver_msg", msg);
}

/// 仅追加缓冲（例如调用方只能用 `Window::emit` 时先 `record` 再自行 emit）。
#[cfg(test)]
pub(crate) fn record(msg: &AIDriverMsg) {
    if let Ok(mut q) = RING.lock() {
        q.push_back(msg.clone());
        while q.len() > MAX_ENTRIES {
            q.pop_front();
        }
    }
}

/// 返回从旧到新排序的快照（适合 JSON 与 MCP）。
pub fn snapshot() -> Vec<AIDriverMsg> {
    RING
        .lock()
        .map(|q| q.iter().cloned().collect())
        .unwrap_or_default()
}

#[cfg(test)]
#[test]
fn recent_digest_filters_session_and_caps_lines() {
    const SID_A: &str = "digest_test_session_a";
    const SID_B: &str = "digest_test_session_b";
    for i in 0..5 {
        let m = AIDriverMsg {
            session_id: SID_A.to_string(),
            thought: format!("thought-a-{i}"),
            action: format!("ACT_A{i}"),
            backend: None,
            auto_replied: None,
            task_id: None,
            phase: None,
            at: None,
        };
        record(&m);
    }
    let m_other = AIDriverMsg {
        session_id: SID_B.to_string(),
        thought: "noise".to_string(),
        action: "OTHER".to_string(),
        backend: None,
        auto_replied: None,
        task_id: None,
        phase: None,
        at: None,
    };
    record(&m_other);
    let d = recent_digest_for_session(SID_A, 3);
    assert!(d.contains("thought-a-2"));
    assert!(d.contains("thought-a-4"));
    assert!(!d.contains("thought-a-1"));
    assert!(!d.contains("noise"));
}

#[cfg(test)]
#[test]
fn ring_truncates_over_max() {
    use crate::AIDriverMsg;
    for i in 0..MAX_ENTRIES + 10 {
        let m = AIDriverMsg {
            session_id: "main".to_string(),
            thought: format!("t{i}"),
            action: "TEST".to_string(),
            backend: None,
            auto_replied: None,
            task_id: None,
            phase: None,
            at: None,
        };
        record(&m);
    }
    let s = snapshot();
    assert_eq!(s.len(), MAX_ENTRIES);
    assert_eq!(s.last().unwrap().thought, format!("t{}", MAX_ENTRIES + 9));
}
