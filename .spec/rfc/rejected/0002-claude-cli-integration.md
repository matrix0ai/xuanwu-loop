# RFC 0002: Claude CLI (claude-code) Engineering Specification

**Status:** Superseded
- **Created**: 2026-03-29
- **Revision**: 0.3 (Cross-ref split: 0005 / 0006 / 0004)

---

> **Closing note (2026-12-31):** Superseded by 0014. The Xuanwu agent reads the screen and decides; the context injection and approval table here were not built as written.

## 📖 Summary

This RFC specifies how **xuanwu (玄武)** will host and automate the **Claude CLI (`claude-code`)**. The goal is to provide a native PTY environment for Claude while using our internal **AI Driver** to intercept and auto-approve Claude's terminal actions.

**AI Driver agent** (observe → decide → automate, task queue, log) — **RFC 0005**. **Local LLM HTTP** (oMLX, Ollama, auth, health) — **RFC 0006**. **Persistence** (`~/.xuanwu`, workspace `.xuanwu`) — **RFC 0004**. **PTY / IPC shell** — **RFC 0001** only. This RFC focuses on **Claude-specific** TUI, layout, and regex behavior.

### Multi-CLI rollout order

Product default for agent PTY spawn and roadmap priority: **Cursor CLI first**, **Claude second**, **Codex third**. Shared SessionManager, buffer, and AI Driver infrastructure apply to all three; this RFC owns Claude-specific TUI and regex behavior.

---

## 🏗 Process Management (Tauri + Rust)

### 1. Spawning the Driver
Each `PtySession` in the **xuanwu** backend can optionally be initialized with the `claude` command.
```rust
struct ClaudeDriver {
    session_id: String,
    // The underlying PTY process
    process_handle: Box<dyn PtyMaster + Send>,
}
```

### 2. TUI & xterm.js Optimization
The `claude` CLI uses complex ANSI sequences for loaders, markdown tables, and interactive selections.
- **Buffer Handling**: The `xterm.js` instance must use the `WebglAddon` to handle the high-throughput rendering of Claude's markdown responses.
- **Resizing**: The backend `pt_resize` command must strictly sync with the `claude` process to avoid layout breakage in the TUI.

---

## 🧠 The "Auto-Claude" Feedback Loop

### Interception Middleware
The **xuanwu** backend intercepts Claude's interactive prompts.

| Prompt Type | Pattern (Regex) | Automation Response |
| :--- | :--- | :--- |
| **Command Approval** | `(?i)allow.*execution.*\[y/N\]\?` | Default: `y\n` (if confidence > 0.9) |
| **File Read** | `(?i)read.*file.*\[y/N\]\?` | Default: `y\n` |
| **Submission** | `(?i)submit.*changes.*\[y/N\]\?` | Default: `suggest` (wait for user) |

### Context Injection (The "Smart" Part)
The **xuanwu** backend provides the current **File Tree** and **Task List** context to the `claude` process by injecting it into the PTY buffer as hidden system instructions if necessary (or via a specialized `config` file).

---

## 🛠 Multi-Window Isolation
- **Per-Window Context**: Window A can run `claude` in `/project/root`, while Window B runs `claude` in `/project/packages/ui`.
- **Identity**: If supported by the CLI, **xuanwu** can pass different `--provider` or `--profile` flags per session.

---

## 📅 Phased Implementation

1.  **Binary Hosting**: Ensure `claude` can be spawned and rendered in the `xterm.js` window.
2.  **Pattern Library**: Build the regex library for Claude's specific prompt styles.
3.  **Hugging Face Filtering**: Strip out Claude's "thinking" progress bars from the AI Log to keep it clean.
