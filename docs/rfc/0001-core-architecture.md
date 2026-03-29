# RFC 0001: Core Shell — PTY Session & Desktop Bridge

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.4 (**narrow scope** — shell/IPC only; see RFC index below)

---

## 📖 Summary

This RFC defines **only** the **xuanwu (玄武) terminal core**: **Tauri v2** desktop shell, **portable-pty** sessions, window-scoped routing, and the minimal **IPC** between Rust and the React UI.

It **does not** specify the AI Driver, task orchestration, or LLM HTTP contracts—those live in dedicated RFCs so each document stays **one concern**.

---

## 📚 RFC index (one topic per RFC)

| RFC | Topic |
| :--- | :--- |
| **0001** (this) | PTY session manager, resize/input, core events/commands |
| **0002** | Claude CLI hosting, TUI/regex (agent CLI specifics) |
| **0003** | Tauri MCP server |
| **0004** | Persistence: workspace `.xuanwu/` & global `~/.xuanwu/settings.toml` |
| **0005** | **AI Driver agent** — observe terminal, decide, automate; **task queue**; AI Driver log |
| **0006** | **Local LLM backends** — oMLX (OpenAI-compat) & Ollama endpoints, auth, model pick, health |
| **0007** | **RFC authoring & change policy** — one concern per doc; no mono-RFC growth |

---

## 🏗 Session manager

- **State**: `SessionManager` (`tauri::State`) maps **`window.label()`** → `Arc<Mutex<PtySession>>`.
- **PtySession**: `MasterPty` + `writer` + rolling **byte buffer** (tail capped ~**8 KiB** — used as *raw* context by higher layers; see RFC 0005).

---

## 🪟 Isolation & routing

- One PTY per window label (e.g. `main`).
- `p_input` / `pt_resize` resolve the session from the **invoking** window.

---

## 📡 IPC — implemented shape

### Rust → frontend (events)

| Event | Payload (camelCase) | Purpose |
| :--- | :--- | :--- |
| `pt_output` | `sessionId`, `data` | Stream terminal bytes to xterm.js |
| `ai_driver_msg` | `sessionId`, `thought`, `action`, optional `backend`, `autoReplied` | **AI Driver log** stream (RFC 0005) |

### Frontend → Rust (commands)

| Command | Purpose |
| :--- | :--- |
| `spawn_session` | Optional `command`, optional `cwd` |
| `p_input` | PTY stdin |
| `pt_resize` | Rows/cols |

Other commands (**settings**, **LLM health**, **global file open**) are **not** core shell primitives; they are documented in **RFC 0004** and **RFC 0006**.

---

## 🎨 Frontend shell layout (reference)

Three-column **chrome**: sidebar (files, git, shortcuts), main (**terminal** + **AI Driver log** viewport), task panel. Layout details may evolve independently of PTY semantics.

---

## 📅 Milestones (shell only)

- **M1**: PTY bridge + session map — **implemented** (evolving).
- **M2**: xterm wiring + `pt_output` / `p_input` / `pt_resize` — **implemented** (evolving).
