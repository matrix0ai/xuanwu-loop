# RFC 0001: Core Shell — PTY Session & Desktop Bridge

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.7 (**Baize app identity**; RFC index — task FIFO / refine / inject normative in **0009**, not 0005)

> **Pending change (Draft):** RFC 0015 (tmux sessions) and RFC 0017 (one project window per repo) will change session ownership and routing. The text below describes current behavior until then.

---

## 📖 Summary

This RFC defines **only** the **Baize terminal core**: **Tauri v2** desktop shell, **portable-pty** sessions, window-scoped routing, and the minimal **IPC** between Rust and the React UI.

It **does not** specify the AI Driver, task orchestration, or LLM HTTP contracts—those live in dedicated RFCs so each document stays **one concern**.

### Revision 0.7 — 2026-10-03

- Rebrand desktop product to **Baize**; macOS application bundle is **`Baize.app`**.
- Set Tauri bundle identifier to **`io.conouch.baize`**.
- Keep existing `.xuanwu/`, `~/.xuanwu/`, `XUANWU_*`, and `@xuanwu/*` names as compatibility contracts; this identity change does not migrate user data or rename packages.

## Application identity

| Property | Value |
| :--- | :--- |
| Product/display name | `Baize` |
| macOS bundle name | `Baize.app` |
| Tauri bundle identifier | `io.conouch.baize` |

The bundle identifier is the operating-system application identity. Changing it from `com.xuanwu.app` gives Baize a new OS identity; persisted workspace and global settings remain under `.xuanwu/` and `~/.xuanwu/` until a separate migration is specified.

---

## 📚 RFC index (one topic per RFC)

| RFC | Topic |
| :--- | :--- |
| **0001** (this) | PTY session manager, resize/input, core events/commands |
| **0002** | Claude CLI hosting, TUI/regex (agent CLI specifics) |
| **0003** | Tauri MCP server |
| **0004** | Persistence: workspace `.xuanwu/` & global `~/.xuanwu/settings.toml` |
| **0005** | **AI Driver agent** — observe terminal, decide, automate; AI Driver log (**task FIFO + refine + inject: RFC 0009**) |
| **0006** | **Local LLM backends** — oMLX (OpenAI-compat) & Ollama endpoints, auth, model pick, health |
| **0007** | **RFC authoring & change policy** — one concern per doc; no mono-RFC growth |
| **0008** | **In-app global settings** — edit ~/.xuanwu LLM fields in UI (not IDE-first) |
| **0009** | **Task queue** — FIFO, LLM refine (oMLX-first), inject PTY |
| **0010** | **AI Driver prompt patterns** — `P-CONFIRM`, `P-REFINE`, OODA-stage mapping per LLM call |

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
