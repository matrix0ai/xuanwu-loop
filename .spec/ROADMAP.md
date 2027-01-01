# Xuanwu Roadmap 🚀

Xuanwu is a **loop manager**: it runs one loop per task in a coding CLI, and the **Xuanwu agent** (its decision agent, on a CLI runtime) decides how to continue.

**Loop design (Implemented):** [0012](rfc/completed/0012-loop-manager.md) loop manager, [0016](rfc/completed/0016-workspace-window-layout.md) window layout, [0017](rfc/completed/0017-multi-window-repo-list.md) repo list and project windows, [0018](rfc/completed/0018-agent-access-mcp-skill.md) agent access through MCP and a skill. The sections below describe what ships today.

**RFC catalog:** the **function → spec** tables below are the single source of truth for **what is specified vs shipped** (see Notes column and each RFC’s status section).

---

## 📚 RFC index & authoring

**Policy:** [RFC 0007 — Authoring & change policy](rfc/completed/0007-rfc-authoring-policy.md)

**Rule of thumb:** new behavior or a new public contract → **new RFC** or **revise the RFC that owns that topic** — do not grow one file into a mono-spec.

### Function → RFC (product ↔ spec)

Trace **what the app does** to the **normative RFC**. Implementation may lag; each RFC’s “Implementation status” / snapshot section records gaps.

| User-visible function | Owns spec (RFC) | Notes |
| :--- | :--- | :--- |
| Terminal session (PTY), send keys, resize, window-scoped | **[0001](rfc/completed/0001-core-architecture.md)** | `spawn_session`, `p_input`, `pt_resize`; not the AI layer. |
| Workspace open, `.xuanwu/` settings, `last_workspace`, task JSON on disk | **[0004](rfc/completed/0004-workspace-persistence.md)** | Per-folder + global `~/.xuanwu/settings.toml` merge rules. |
| Global LLM endpoints (oMLX / Ollama), env override order, health probe | **[0006](rfc/completed/0006-local-llm-backends.md)** | Rust `ai_driver`; footer health line. |
| AI Driver: watch PTY output, LLM decide, auto-reply, debounce, `ai_driver_msg` | **[0005](rfc/completed/0005-ai-driver-agent.md)** | MVP confirm；环形日志 + `get_ai_driver_state`；可选 **`OBSERVE_HEARTBEAT`**；**0010** `P-MONITOR` v1。**任务 FIFO / refine / 注入 → [0009](rfc/rejected/0009-task-queue-refine-pty.md)**。 |
| AI Driver: **named LLM prompt patterns** (`P-CONFIRM`, `P-REFINE`, …), fixed I/O per call | **[0010](rfc/completed/0010-ai-driver-prompt-patterns.md)** | Normative schemas; pairs with **0005** / **0009**; **`P-MONITOR`** v1 已实现（可选心跳）。 |
| Task FIFO, idle auto-run, **oMLX-first refine**, inject PTY | **[0009](rfc/rejected/0009-task-queue-refine-pty.md)** | Rust `task_runner` + `P-REFINE`; UI 同步 `workspace_tasks_updated`。 |
| Task panel **rich composer**, **`@` 文件引用**, **Shift+Enter** 入队 | **[0011](rfc/completed/0011-task-input-rich-references.md)** | 与 0009 正交：只规定输入区交互与序列化；runner 仍以 0009 为准。 |
| Global settings UI: form + Monaco TOML, save merge vs raw | **[0008](rfc/completed/0008-in-app-global-settings-ui.md)** | `get_global_settings` / `save_global_settings` / `*_raw`. |
| Work **settings** UI: `preferred_cli`, `llm_provider` file + env | **[0004](rfc/completed/0004-workspace-persistence.md)** | Same persistence RFC; UI in workspace panel. |
| Claude Code TUI, regex hooks, CLI-specific automation | **[0002](rfc/rejected/0002-claude-cli-integration.md)** | Extends 0005 perception layer for Claude. |
| MCP debug bridge / tools | **[0003](rfc/rejected/0003-tauri-mcp-server.md)** | `127.0.0.1` HTTP（`XUANWU_MCP_HTTP_PORT`）+ `@xuanwu/mcp`；`/v1/meta`；`mcp_list_pty_sessions` / `mcp_inspect_pty_buffer`。 |
| How to write / split RFCs | **[0007](rfc/completed/0007-rfc-authoring-policy.md)** | Meta only. |

### RFC list (by ID)

| ID | Title | Scope |
| :--- | :--- | :--- |
| [0001](rfc/completed/0001-core-architecture.md) | Core shell | PTY session manager, core IPC, layout pointer |
| [0002](rfc/rejected/0002-claude-cli-integration.md) | Claude CLI | Claude/Code TUI, regex, automation hooks |
| [0003](rfc/rejected/0003-tauri-mcp-server.md) | MCP server | Debug bridge, tools |
| [0004](rfc/completed/0004-workspace-persistence.md) | Persistence | `.xuanwu/` workspace + global `settings.toml` |
| [0005](rfc/completed/0005-ai-driver-agent.md) | AI Driver agent | Observe/decide/act, AI log (**task FIFO → [0009](rfc/rejected/0009-task-queue-refine-pty.md)**) |
| [0006](rfc/completed/0006-local-llm-backends.md) | Local LLM | oMLX OpenAI-compat, Ollama, auth, health |
| [0007](rfc/completed/0007-rfc-authoring-policy.md) | RFC policy | One concern per doc; when to create vs revise; no mono-RFC |
| [0008](rfc/completed/0008-in-app-global-settings-ui.md) | Global settings UI | In-app dialog for ~/.xuanwu LLM fields; Monaco raw file |
| [0009](rfc/rejected/0009-task-queue-refine-pty.md) | Task queue + refine | FIFO, refine (oMLX-first), PTY inject; implements 0005 queue target |
| [0010](rfc/completed/0010-ai-driver-prompt-patterns.md) | AI Driver prompt patterns | `P-CONFIRM`, `P-REFINE`, OODA hooks; one pattern per LLM call |
| [0011](rfc/completed/0011-task-input-rich-references.md) | Task input UX | Rich box, `@` refs, Shift+Enter; aligns with 0009 persist → runner |

---

## 🏗 High-Level Architecture
- **Framework**: Tauri (cross-platform desktop app)
- **UI Components**:
  - **Left**: File tree (top) & Git status (bottom)
  - **Middle**: AI agent terminal (top) & AI Driver log (bottom)
  - **Right**: Task list & Rich input (for adding tasks and referencing files)
- **AI Core (as implemented / specified)**:
  - **oMLX + Ollama** for LLM completion and health (**RFC 0006**); provider order **oMLX first** when `llm_provider` is `auto` or `omlx`.
  - **AI Driver** (MVP): regex-gated confirm detection → JSON decision → optional `y\n` (**RFC 0005**).
  - **Task queue**: `task_runner` types the task as written; the Xuanwu agent decides what follows (**RFC 0013 / 0014**).

---

## 🎯 What to build next (aligned with your requirements)

1. **[RFC 0005](rfc/completed/0005-ai-driver-agent.md) — Richer auto-drive**  
   - **Shipped:** `host_cli_patterns`；可选 **`OBSERVE_HEARTBEAT`**；可选 **`P-MONITOR`**（`XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT`，**每 tick 对每个有缓冲的 PTY 各一次**；**同会话 `ai_driver_msg` digest** 注入 `build_monitor_prompt`）。  
   - **Next:** 更多触发策略、跨会话摘要（若需要）、模型返回的安全按键序列（仍 gated）。  
   - **Actuation:** optional safe key sequences from model output (still gated; today MVP is literal `y\n` / Codex `a\n`).

2. **[RFC 0003](rfc/rejected/0003-tauri-mcp-server.md) — MCP ↔ Rust**  
   - **Shipped:** localhost HTTP（仅 `127.0.0.1`）、`GET /v1/meta`、`mcp_*`、`get_ai_driver_state`、MCP 工具 **`get_http_bridge_meta`**、RFC 0003 **Security & binding** 节。  
   - **Repo CI:** `.github/workflows/ci.yml`（Vitest + tsc + `cargo test`）。  
   - **Next:** 可选 WebSocket 传输、更细粒度 scope（若需要）。

3. **CLI depth** — [**RFC 0002**](rfc/rejected/0002-claude-cli-integration.md)  
   - 更完整的 **TUI / regex 模式库**（按宿主扩展）；Codex / Cursor / Claude 基线已见 **§2–4** 与 `host_cli_patterns.rs`。

4. **0009 polish (incremental)**  
   - Richer task authoring in UI (title / **notes** for `P-REFINE`); optional timeouts / auto-`done` policies as needed.

5. **Hygiene**  
   - Keep **Milestones** below in sync with shipped code when behavior changes.  
   - **HF / noise reduction:** do **not** track here until a dedicated RFC exists (milestone §7 stays “defer”).

---

## 📍 Milestones

### 1. Project Initialization & Structure
- [x] Initialize Tauri project
- [x] Set up RFC and task tracking system
- [x] Define basic PTY integration (`portable-pty`, `spawn_session`, reader thread)

### 2. Claude CLI Integration (xuanwu-driver)
- [x] PTY hosts Claude (and other CLIs) via `preferred_cli`
- [x] Claude 分支确认 alternation（`host_cli_patterns.rs`；完整 TUI 库仍扩展中，**RFC 0002**）
- [x] Local LLM auto-approval MVP (shared path; **oMLX first** when configured)

### 3. Cursor CLI Integration (xuanwu-driver)
- [x] Spawn order includes Cursor `agent` CLI (see `AI_CLI_SPAWN_ORDER`)
- [x] Cursor 分支确认 alternation（`host_cli_patterns.rs`；完整模式库仍扩展中）
- [x] Shared AI Driver confirm path (**RFC 0005** / **0006**)

### 4. Codex CLI Integration
- [x] Host `codex` in PTY（与 Cursor / Claude 同一 `spawn_session` / `AI_CLI_SPAWN_ORDER` 管线；`preferred_cli` / `auto` 已支持）
- [x] Codex 确认类感知 + 自动批准按键（`host_cli_patterns`：路径/命令名驱动；MVP 批准为 **`a\n`** 对应 `[a] Accept once`，非 `y\n`）

### 5. Tauri MCP Server (Debug & Logic)
- [x] Draft RFC 0003
- [x] Build `@xuanwu/mcp` package
- [x] Connect the MCP logic to the Rust SessionManager (`mcp_http` + env `XUANWU_MCP_HTTP_PORT`)
- [x] Implement `inspect_pty_buffer` tool for AI debugging (HTTP `/v1/buffer` + MCP tool)

### 6. Core UI Implementation
- [x] 3-column layout (sidebar / terminal+log / tasks)
- [x] xterm.js terminal
- [x] File tree + Git status (sidebar)

### 7. AI Automation Driver
- [x] Local LLM integration (**oMLX + Ollama**, **RFC 0006**)
- [ ] Optional HF / noise reduction — **out of roadmap until RFC** (see §Hygiene above)
- [x] AI Driver MVP (**RFC 0005**): confirm regex + LLM JSON + debounce + auto `y`
- [x] Task queue runner + refine + inject (**RFC 0009**)
- [~] Always-on AI log（**可选** `OBSERVE_HEARTBEAT` + 环形日志）/ 更广检测仍扩展（**RFC 0005**）


---

## 📈 Long-Term Vision
- Support for multiple AI backends in priority order: **Claude CLI**, **Cursor CLI**, **Codex CLI**, then others (e.g. Gemini)
- Advanced agentic code driving capabilities.
| 0012 | [Loop manager (Umbrella)](rfc/completed/0012-loop-manager.md) | Implemented |
| 0013 | [Task file, turn limit and schedule (child of 0012)](rfc/completed/0013-loop-task-file.md) | Implemented |
| 0014 | [Xuanwu agent: decisions via CLI runtime (child of 0012)](rfc/completed/0014-loop-xuanwu-agent.md) | Implemented |
| 0015 | [tmux sessions and libghostty-vt screen state (child of 0012)](rfc/completed/0015-loop-terminal-tmux.md) | Implemented |
| 0016 | [Project window layout](rfc/completed/0016-workspace-window-layout.md) | Implemented |
| 0017 | [Multiple project windows and repo list](rfc/completed/0017-multi-window-repo-list.md) | Implemented |
| 0018 | [Agent access through MCP and skill](rfc/completed/0018-agent-access-mcp-skill.md) | Implemented |
| 0019 | [Xuanwu theme: Han lacquer, switchable](rfc/completed/0019-xuanwu-theme.md) | Implemented |
