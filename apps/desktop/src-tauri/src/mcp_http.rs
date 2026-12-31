//! RFC 0003：本地 HTTP 桥（仅 `127.0.0.1`），供 `@xuanwu/mcp` 读取 PTY 缓冲与元数据。
//!
//! 启用：设置环境变量 `XUANWU_MCP_HTTP_PORT`（例如 `9847`）。可选 `XUANWU_MCP_HTTP_TOKEN` 要求数据路由带 `Authorization: Bearer <token>`（`/health`、`/v1/meta` 除外）。

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::SessionManager;

/// 环境变量：监听端口；未设置或 `0` 则不启动 HTTP 服务。
pub const ENV_MCP_HTTP_PORT: &str = "XUANWU_MCP_HTTP_PORT";
/// 环境变量：非空则校验 `Authorization: Bearer …`
pub const ENV_MCP_HTTP_TOKEN: &str = "XUANWU_MCP_HTTP_TOKEN";

/// HTTP JSON API 修订号（与 `McpHttpMeta.revision` 同步；破坏性路由变更时递增）。
pub const MCP_HTTP_API_REVISION: u32 = 1;

/// 仅绑定本机回环（与 `spawn_if_enabled` 一致）。
pub const MCP_HTTP_BIND: &str = "127.0.0.1";

/// `GET /v1/meta` 响应（camelCase，与前端/MCP 习惯一致）。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpHttpMeta {
    pub ok: bool,
    pub service: &'static str,
    pub version: &'static str,
    pub revision: u32,
    pub bind: &'static str,
    pub routes: Vec<&'static str>,
    /// 进程是否配置了 `XUANWU_MCP_HTTP_TOKEN`（为 true 时敏感路由需 Bearer）。
    pub auth_configured: bool,
}

#[derive(Clone)]
struct McpHttpState {
    sessions: SessionManager,
    token: Option<String>,
}

/// 与 MCP / `invoke` 共用的会话摘要。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpPtySessionRow {
    pub label: String,
    pub buffer_len: usize,
    /// UTF-8 有损预览（尾部至多约 512 字节字符边界内）。
    pub preview_tail: String,
}

#[derive(Debug, Deserialize)]
pub struct InspectBufferQuery {
    pub label: String,
    #[serde(default)]
    pub max: Option<usize>,
}

fn auth_or_401(headers: &HeaderMap, token: &Option<String>) -> Result<(), StatusCode> {
    let Some(expected) = token else {
        return Ok(());
    };
    let got = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let want = format!("Bearer {expected}");
    match got {
        Some(s) if s == want => Ok(()),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

/// 供 Tauri `invoke` 与 HTTP 共用。
pub fn list_pty_sessions(sessions: &SessionManager) -> Vec<McpPtySessionRow> {
    let map = match sessions.sessions.lock() {
        Ok(m) => m,
        Err(_) => return vec![],
    };
    let mut out = Vec::new();
    for (label, sess_arc) in map.iter() {
        if let Ok(sess) = sess_arc.lock() {
            let preview = tail_preview_utf8(&sess.buffer, 512);
            out.push(McpPtySessionRow {
                label: label.clone(),
                buffer_len: sess.buffer.len(),
                preview_tail: preview,
            });
        }
    }
    out
}

pub(crate) fn tail_preview_utf8(buf: &[u8], max_chars: usize) -> String {
    if buf.is_empty() {
        return String::new();
    }
    let s = String::from_utf8_lossy(buf);
    let t = s.chars().rev().take(max_chars).collect::<String>();
    t.chars().rev().collect()
}

/// 返回窗口对应 PTY 滚动缓冲的 UTF-8 有损文本（尾部 `max_bytes` 字节上限，默认 8192）。
pub fn inspect_pty_buffer(sessions: &SessionManager, label: &str, max_bytes: Option<usize>) -> Result<String, String> {
    let cap = max_bytes.unwrap_or(8192).max(256).min(65_536);
    let map = sessions.sessions.lock().map_err(|e| e.to_string())?;
    let sess_arc = map.get(label).ok_or_else(|| format!("无此会话: {label}"))?;
    let sess = sess_arc.lock().map_err(|e| e.to_string())?;
    let buf = &sess.buffer;
    if buf.is_empty() {
        return Ok(String::new());
    }
    let start = buf.len().saturating_sub(cap);
    Ok(String::from_utf8_lossy(&buf[start..]).into_owned())
}

async fn http_health() -> &'static str {
    "ok"
}

async fn http_meta(State(state): State<McpHttpState>) -> Json<McpHttpMeta> {
    Json(McpHttpMeta {
        ok: true,
        service: "xuanwu-mcp-http",
        version: env!("CARGO_PKG_VERSION"),
        revision: MCP_HTTP_API_REVISION,
        bind: MCP_HTTP_BIND,
        routes: vec![
            "/health",
            "/v1/meta",
            "/v1/sessions",
            "/v1/ai_driver_log",
            "/v1/buffer",
            "/v1/projects",
            "/v1/tasks",
            "/v1/tasks/cancel",
            "/v1/task_log",
        ],
        auth_configured: state.token.is_some(),
    })
}

async fn http_list(
    State(state): State<McpHttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<McpPtySessionRow>>, StatusCode> {
    auth_or_401(&headers, &state.token)?;
    Ok(Json(list_pty_sessions(&state.sessions)))
}

async fn http_ai_driver_log(
    State(state): State<McpHttpState>,
    headers: HeaderMap,
) -> Result<Json<Vec<crate::AIDriverMsg>>, StatusCode> {
    auth_or_401(&headers, &state.token)?;
    Ok(Json(crate::ai_driver_log::snapshot()))
}

async fn http_buffer(
    State(state): State<McpHttpState>,
    headers: HeaderMap,
    Query(q): Query<InspectBufferQuery>,
) -> Result<String, StatusCode> {
    auth_or_401(&headers, &state.token)?;
    match inspect_pty_buffer(&state.sessions, &q.label, q.max) {
        Ok(s) => Ok(s),
        Err(e) => {
            if e.contains("无此会话") {
                Err(StatusCode::NOT_FOUND)
            } else {
                Err(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

#[derive(serde::Serialize)]
struct BridgeFile<'a> {
    port: u16,
    token: &'a str,
}

/// Where the MCP server finds the port and token; readable by this user only.
fn write_bridge_file(port: u16, token: &str) -> Result<(), String> {
    use std::io::Write;
    let path = crate::global_settings::settings_path()?.with_file_name("bridge.json");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let json = serde_json::to_vec(&BridgeFile { port, token }).map_err(|e| e.to_string())?;
    options
        .open(path)
        .and_then(|mut f| f.write_all(&json))
        .map_err(|e| e.to_string())
}

/// Always on, bound to `127.0.0.1`. The env variables fix the port or token.
pub fn spawn(sessions: SessionManager, on_change: crate::agent_api::OnChange) {
    let port: u16 = std::env::var(ENV_MCP_HTTP_PORT)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let token = std::env::var(ENV_MCP_HTTP_TOKEN)
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .map_or_else(crate::agent_api::random_token, Ok);
    let token = match token {
        Ok(t) => t,
        Err(e) => return eprintln!("[xuanwu MCP HTTP] no token: {e}"),
    };
    let state = McpHttpState {
        sessions,
        token: Some(token.clone()),
    };

    tauri::async_runtime::spawn(async move {
        let api = crate::agent_api::AgentApi {
            token: token.clone(),
            on_change,
        };
        let app = Router::new()
            .route("/health", get(http_health))
            .route("/v1/meta", get(http_meta))
            .route("/v1/sessions", get(http_list))
            .route("/v1/ai_driver_log", get(http_ai_driver_log))
            .route("/v1/buffer", get(http_buffer))
            .with_state(state)
            .merge(crate::agent_api::routes(api));

        let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
        let bound = async {
            let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| e.to_string())?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            write_bridge_file(port, &token)?;
            Ok::<_, String>(listener)
        };
        match bound.await {
            Ok(listener) => {
                if let Err(e) = axum::serve(listener, app).await {
                    eprintln!("[xuanwu MCP HTTP] stopped: {e}");
                }
            }
            Err(e) => eprintln!("[xuanwu MCP HTTP] not started: {e}"),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_http_meta_json_shape() {
        let m = McpHttpMeta {
            ok: true,
            service: "xuanwu-mcp-http",
            version: env!("CARGO_PKG_VERSION"),
            revision: MCP_HTTP_API_REVISION,
            bind: MCP_HTTP_BIND,
            routes: vec!["/health"],
            auth_configured: false,
        };
        let s = serde_json::to_string(&m).unwrap();
        assert!(s.contains("\"revision\":"));
        assert!(s.contains("\"authConfigured\":"));
    }

    #[test]
    fn tail_preview_keeps_tail_chars() {
        use super::tail_preview_utf8;
        let s: Vec<u8> = (0..100)
            .map(|i| b'a' + (i % 26) as u8)
            .collect();
        let p = tail_preview_utf8(&s, 10);
        assert_eq!(p.len(), 10);
    }
}
