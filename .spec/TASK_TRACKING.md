# Task tracking (function ↔ RFC)

Granular work items are grouped by **user-facing function** and the **RFC that owns the behavior**. Prefer updating the RFC status table when scope is normative.

**RFC index (function → spec, list by ID):** **`ROADMAP.md`**.

---

## RFC 0001 — Core shell (PTY / IPC)

| function | RFC § | Status |
| :--- | :--- | :--- |
| `spawn_session` + `portable-pty`, per-window session | Session manager | Done (iterate on edge cases) |
| `p_input`, `pt_resize` routed by window | Isolation & routing | Done |
| PTY reader thread → frontend `pt_output` | Events (see 0001) | Done |

- [x] Core events: `pt_output` + `ai_driver_msg` (see RFC 0001 table); PTY buffer tail cap ~8 KiB in `lib.rs` reader loop.

---

## RFC 0004 — Persistence

| function | RFC § | Status |
| :--- | :--- | :--- |
| `.xuanwu/settings.toml` (`preferred_cli`, `llm_provider`) | Workspace file | Done |
| Global `~/.xuanwu/settings.toml` merge + `last_workspace` | Global file | Done |
| Workspace `task.toml` from UI | 0004 / 0009 | Done (`TaskTomlFile { tasks }` 根表 + `save_workspace_data`) |

---

## RFC 0005 — AI Driver agent

| function | RFC § | Status |
| :--- | :--- | :--- |
| Regex / heuristic → LLM JSON → optional PTY write + debounce | Agent model | MVP |
| `ai_driver_msg` → AIDriverLog | AI Driver log | MVP |
| Continuous “idle / phase” log lines (not only on match) | AI Driver log | **Not done** (spec target); optional `OBSERVE_HEARTBEAT` / `P-MONITOR` shipped per RFC 0005/0010 |

*(Task FIFO + refine + inject → **RFC 0009**.)*

---

## RFC 0009 — Task queue + refine + PTY inject

| function | RFC § | Status |
| :--- | :--- | :--- |
| Task record fields + states (`queued` / `running` / …) | Task record + FSM | Done (`task_runner.rs`) |
| Idle runner: no `running` → pop FIFO `queued` | Runner algorithm | Done |
| Refine via LLM with **oMLX first** (`auto` / `omlx`) | Refine step | Done (`P-REFINE`) |
| Inject refined `lines` to PTY writer | Inject | Done |
| `TASK_*` telemetry on `ai_driver_msg` | Telemetry | Done (incl. `TASK_QUEUE_WAIT_PTY`, `TASK_RUNNER_ERROR`, refine/inject/done/cancel) |
| PTY-ready retry | Runner trigger § | Done (`Terminal` → `try_run_task_queue` after spawn; RFC 0009) |
| `get_ai_driver_state` → `AIDriverLog` mount hydrate | 0005 log + 0003 ring | Done |

**UI composer** (`@`, Shift+Enter, rich box) → **[RFC 0011](rfc/completed/0011-task-input-rich-references.md)** (orthogonal).

---

## RFC 0011 — Task input (rich composer, `@`, keyboard)

| function | RFC § | Status |
| :--- | :--- | :--- |
| Shift+Enter → enqueue + persist → idle runner | Normative interaction | Done (`TaskComposer`, `save_workspace_data`) |
| `@` picker + workspace-relative paths | `@` model | Done (`list_workspace_paths_for_picker`, `TaskComposer`) |
| `activeFilePath` / 「@当前文件」 | `@` model | Done (`Sidebar` + `TaskComposer`) |
| `references[]` + `build_refine_prompt` 合并 | Phase B | Done (`task_runner` / `ai_driver`, `taskReferences.ts`) |

---

## RFC 0006 — Local LLM backends

| function | RFC § | Status |
| :--- | :--- | :--- |
| oMLX OpenAI-compat + Ollama, env > file > defaults | Endpoints | MVP |
| `ai_driver_llm_health` + footer status | Health | MVP |

---

## RFC 0008 — In-app global settings

| function | RFC § | Status |
| :--- | :--- | :--- |
| Form tab → `save_global_settings` merge | UX | Done |
| Monaco tab → `get_global_settings_raw` / `save_global_settings_raw` | UX | Done |
| Radix dialog + tabs | Shell | Done |

---

## RFC 0002 — Claude CLI integration

| function | RFC § | Status |
| :--- | :--- | :--- |
| Claude-specific prompts / regex library | TUI hooks | Draft / partial |
| Ollama–Claude bridge (if distinct from 0005/0006) | Integration | Not done |

---

## RFC 0003 — MCP server

| function | RFC § | Status |
| :--- | :--- | :--- |
| MCP package / draft | Transport | Draft |
| Live bridge to Tauri session metadata | Tools | Not done |

---

## Product notes (implementation, not alternate spec)

- **Auto CLI spawn order** when `preferred_cli = auto`: **Cursor (`agent`) → Claude (`claude`) → Codex (`codex`)** — see `apps/desktop/src/lib/cliCommands.ts`. Document in RFC when CLI surface is stabilized (today: code is source of truth; consider a short **0002** revision or **CLI spawn** note under 0004).

---

## Completed (archive)

_Move rows here when done end-to-end per RFC acceptance._

- (none recorded yet)

## Done
- [x] Implement RFC 0012: Loop manager (Umbrella) (RFC 0012)
  - [x] Implement RFC 0013: Task file, turn limit and schedule (child of 0012) (RFC 0013)
  - [x] Implement RFC 0014: Xuanwu agent: decisions via CLI runtime (child of 0012) (RFC 0014)
  - [x] Implement RFC 0015: tmux sessions and libghostty-vt screen state (child of 0012) (RFC 0015)
- [x] Implement RFC 0016: Project window layout (RFC 0016)
- [x] Implement RFC 0017: Multiple project windows and repo list (RFC 0017)
- [x] Implement RFC 0018: Agent access through MCP and skill (RFC 0018)
- [x] Implement RFC 0019: Xuanwu theme: Han lacquer, switchable (RFC 0019)
- [x] Implement RFC 0001: Core Shell — PTY Session & Desktop Bridge (RFC 0001)
- [x] Implement RFC 0004: Persistence — Workspace `.xuanwu/` & Global `~/.xuanwu/` (RFC 0004)
- [x] Implement RFC 0005: AI Driver Agent — Observation, Decisions, Task Queue & Log (RFC 0005)
- [x] Implement RFC 0006: Local LLM Backends — oMLX (OpenAI-Compatible) & Ollama (RFC 0006)
- [x] Implement RFC 0008: In-App Global Settings UI (RFC 0008)
- [x] Implement RFC 0010: AI Driver — Prompt Contracts & Agentic Patterns (RFC 0010)
- [x] Implement RFC 0011: Task Panel — Rich Composer, `@` File References, Keyboard Submit (RFC 0011)
- [x] Implement RFC 0002: Claude CLI (claude-code) Engineering Specification (RFC 0002) — superseded by 0014, not built as written
- [x] Implement RFC 0003: Tauri MCP Server for AI-Driven Debugging (RFC 0003) — superseded by 0018, not built as written
- [x] Implement RFC 0009: Task Queue — Idle Dequeue, oMLX-First Refine, PTY Inject (RFC 0009) — superseded by 0014, not built as written
- [x] Implement RFC 0007: RFC Authoring & Change Policy (No Mono-RFCs) (RFC 0007)

