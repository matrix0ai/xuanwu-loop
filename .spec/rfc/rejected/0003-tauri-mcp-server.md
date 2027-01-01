# RFC 0003: Tauri MCP Server for AI-Driven Debugging

**Status:** Superseded
- **Created**: 2026-03-29
- **Revision**: 0.2


---

> **Closing note (2026-12-31):** Superseded by 0018, which defines the current bridge, token file and MCP tools.

## 📖 Summary

This RFC specifies the architecture for a **Model Context Protocol (MCP)** server integrated into **xuanwu (玄武)**. The server allows AI assistants to directly inspect and manipulate the Tauri application's internal state (PTY sessions, window management, event logs).

*Related*: **RFC 0001** (shell/PTY IPC); **RFC 0004** (persistence); **RFC 0005** (AI Driver agent & log); **RFC 0006** (local LLM backends).

---

## 🏗 Architecture

The integration consists of a Rust-side "Metadata Bridge" and a TypeScript-side "MCP SDK Implementation."

### 1. The Metadata Bridge (Rust)
A set of Tauri commands to expose internal state selectively to the MCP server.
```rust
#[tauri::command]
fn get_app_metadata(state: tauri::State<'_, SessionManager>) -> AppMetadata {
    // Collect active window labels, PTY buffer previews, and AI Driver status
}
```

### 2. The MCP Server (TypeScript)
A new package in `packages/mcp` that implements the standard MCP protocol.
- **Transport**: stdio (to be run via `pnpm mcp`).
- **Communication**: Uses `@tauri-apps/api` (or a direct WebSocket) to communicate with the running Tauri app.

---

## 🛠 Toolset (AI Capabilities)

| Tool Name | Parameters | Description |
| :--- | :--- | :--- |
| `list_windows` | None | Returns all active Tauri window labels and their current session IDs. |
| `inspect_session` | `session_id: string` | Returns the last 1024 bytes of the PTY buffer for a specific session. |
| `get_ai_driver_state` | None | Returns the current thought log and auto-pilot status for the AI Driver. |
| `inject_terminal_input` | `session_id, data` | Allows the AI to type into an isolated terminal window. |

---

## 📅 Implementation Plan

1.  **Packages/MCP**: Initialize the package with `@modelcontextprotocol/sdk`.
2.  **Metadata Commands**: Implement `get_app_metadata` in `lib.rs`.
3.  **Bridge Logic**: Connect the MCP server to the Tauri instance via the window-specific IPC channels.

---

## 📅 Implementation status (2026-03-29)

| Item | Status |
| :--- | :--- |
| `@xuanwu/mcp` stdio server | **Implemented** — tools call HTTP bridge |
| SessionManager bridge | **Implemented** — `mcp_http.rs` binds **`127.0.0.1` only**; routes: `/health`, **`/v1/meta`** (JSON), `/v1/sessions`, `/v1/ai_driver_log`, `/v1/buffer` |
| Tauri `invoke` | **`mcp_list_pty_sessions`**, **`mcp_inspect_pty_buffer`**, **`get_ai_driver_state`** |
| optional auth | **`XUANWU_MCP_HTTP_TOKEN`** → require `Authorization: Bearer` |
| AI Driver log ring | **`ai_driver_log.rs`** — last ~200 `ai_driver_msg` rows; all Rust emits go through `record_and_emit` |
| `get_ai_driver_state` | **Implemented** — MCP tool + HTTP + `invoke` |
| `GET /v1/meta` | **Implemented** — `McpHttpMeta`：`version`（`CARGO_PKG_VERSION`）、`revision`（`MCP_HTTP_API_REVISION`）、`routes`、`authConfigured` |

---

## 🔗 Security & binding

1. **Bind address** — **Loopback only** (`127.0.0.1`). Not configurable to `0.0.0.0` in-tree; exposing PTY buffers / logs to the LAN would require an out-of-band reverse proxy and explicit threat review.
2. **Authentication** — **`XUANWU_MCP_HTTP_TOKEN`** (optional): when set, **`/v1/sessions`**, **`/v1/ai_driver_log`**, **`/v1/buffer`** require `Authorization: Bearer <token>`. **`/health`** and **`/v1/meta`** stay unauthenticated for liveness and version discovery.
3. **Port** — **`XUANWU_MCP_HTTP_PORT`**: `0` or unset disables the HTTP server. Pick a non-privileged port; avoid collisions with other local services.
4. **Threat model** — Intended for **developer debugging** on the same machine as the xuanwu desktop app. Do not treat this as a multi-tenant or public API.

---

## Revision history

- **0.1** — Initial bridge + MCP package.
- **0.2** — `GET /v1/meta` + security/binding section.
