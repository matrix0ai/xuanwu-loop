# RFC 0004: Workspace Persistence & Metadata Caching (.xuanwu)

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.1

---

## 📖 Summary

This RFC specifies the storage and lifecycle of application metadata within a workspace. To ensure cross-session stability and state recovery, **xuanwu (玄武)** will maintain a hidden `.xuanwu/` directory in the root of the user's project folder.

---

## 🏗 Storage Architecture

### 1. The `.xuanwu/` Directory
A local cache directory created automatically upon workspace initialization.

### 2. File Schema

#### `session.json`
Stores metadata about the current active terminal session.
```json
{
  "session_id": "main-001",
  "created_at": "2026-03-29T01:32:00Z",
  "cwd": "/path/to/project"
}
```

#### `tasks.json`
Stores the current state of the task panel (cards, statuses, history).
```json
[
  {
    "id": "task-uuid",
    "title": "Build PTY Bridge",
    "status": "done",
    "metadata": {}
  }
]
```

#### `settings.toml`
User-editable workspace preferences (also exposed in the in-app **工作区设置** panel). Controls which agent CLI the PTY tries first.

```toml
# xuanwu workspace settings
# preferred_cli: auto | cursor | claude | codex | shell
#
preferred_cli = "auto"
```

---

## 🛠 Features

| Feature | Description |
| :--- | :--- |
| **Auto-Initialization** | The Rust backend creates `.xuanwu/` during `spawn_session` if it is missing. |
| **Atomic Writes** | Workspace data is synced to disk whenever a task is modified or the AI Driver takes an action. |
| **Settings UI** | `get_workspace_settings` / `save_workspace_settings` read and write `settings.toml`. |
| **ENV override** | 若进程环境变量 `XUANWU_PREFERRED_CLI` 非空且为合法值（`auto` / `cursor` / `claude` / `codex` / `shell`），则**覆盖**文件中的 `preferred_cli` 作为 PTY 生效值；无效值将记录 stderr 并回退到文件。 |
| **Recovery** | (Future) On startup, if a `.xuanwu/` dir exists, the app prompts to "Restore previous session". |

---

## 📅 Implementation Status

1.  **Backend Bridge**: Implemented `save_workspace_data` command in `lib.rs`.
2.  **Session Tracking**: Implemented auto-creation of `session.json` on PTY spawn.
3.  **Frontend Sync**: Task list synced via `save_workspace_data`; settings via `settings.toml` + settings overlay.
