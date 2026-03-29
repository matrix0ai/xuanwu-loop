# RFC 0003: Tauri MCP Server for AI-Driven Debugging

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.1

---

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
