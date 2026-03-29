# RFC 0001: xuanwu (玄武) Core Engineering Specification

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.2 (Detailed Technical Spec)

---

## 📖 Summary

**xuanwu (玄武)** is a high-density, AI-driven terminal shell for power users. It leverages **Tauri v2** for multi-window isolation, **portable-pty** for native terminal sessions, and **Ollama** for automated CLI decision making.

---

## 🏗 Backend Engineering (Rust/Tauri v2)

### 1. `EngineCore` & State Management
MANAGED as a global `tauri::State<'_, Arc<Mutex<HashMap<String, PtySession>>>>`.

```rust
struct SessionManager {
    // Maps window labels (e.g., "main", "isolated-1") to sessions
    sessions: HashMap<String, PtySession>,
}

struct PtySession {
    master: Box<dyn PtyMaster + Send>,
    writer: Arc<Mutex<Box<dyn PtyWriter + Send>>>,
    // Reader handle (tokio task) for real-time binary streaming
    reader_handle: tokio::task::JoinHandle<()>,
}
```

### 2. Multi-Window Session Isolation
- **Context Isolation**: Each window is assigned a unique `session_id`.
- **Command Routing**: All Tauri commands (`p_input`, `p_resize`) REQUIRE this ID.
- **Persistence**: Sessions can be optionally persisted via a backend-level UUID.

### 3. IPC Communication Protocol
- **DOWNSTREAM (Rust -> TS)**: 
  - Event: `pt_output { session_id: String, buffer: Vec<u8> }`
- **UPSTREAM (TS -> Rust)**: 
  - Command: `pt_input(session_id, buffer)`
  - Command: `pt_resize(session_id, rows, cols)`

---

## 🧠 AI Intelligence: The "Digital Driver"

### Interception & Observation
The Rust reader thread buffers the last 1024 bytes. A background task reads this buffer every 50ms to detect "Blocked States" using Regex.

### Pattern Matching Regex List
- **Confirmations**: `(?i)\[y/n\]` or `(?i)proceed\?`
- **Security**: `(?i)password:` or `(?i)passphrase:`
- **Errors**: `(?)exit code [1-9]` or `(?i)merge conflict`

### Ollama "Decision" Prompt Logic
```markdown
### SYSTEM PROMPT
You are 'xuanwu-driver'. You intercept CLI questions. 
Analyze the last 512 bytes of terminal context.
Provide the single most appropriate keyboard response.

### RESPONSE FORMAT
JSON: { "response": "\n", "action": "ENTER", "confidence": 0.95 }
```

---

## 🎨 Frontend Implementation (React)

### 1. `useTerminal` React Hook
A custom hook that manages the lifecycle of the `xterm.js` instance and its connection to the Tauri backend.
```typescript
interface TerminalControls {
  spawn: (command?: string) => Promise<void>;
  input: (data: string) => Promise<void>;
  resize: (rows: u16, cols: u16) => Promise<void>;
}
```
- **Mount**: Calls `spawn_session` and initializes `FitAddon`.
- **Event Listeners**: Sets up `tauri.listen('pt_output')` to write directly to the `xterm` buffer.
- **Resize Listener**: Automatically calls `pt_resize` on window/pane resize.

### 2. 3-Column UI Layout Specification
The dashboard uses a CSS-Grid based high-density layout.

| Section | Component | Purpose |
| :--- | :--- | :--- |
| **LEFT (Admin)** | `FileSidebar` | Managed via `tauri-plugin-fs` for real-time file tree sync. |
| **MIDDLE (Main)** | `TerminalStack` | Houses `XtermView` (top) and `AIDecisionLog` (bottom). |
| **RIGHT (Ops)** | `TaskPanel` | Linked to `TASK_TRACKING.md`; includes `RichInput` for prompt engineering. |

---

## 🧠 AI Intelligence: The "Digital Driver" (Phase 3 Spec)

**xuanwu (玄武)** features a non-blocking automation driver that intercepts terminal output to assist with repetitive or complex CLI questions.

### 1. The Observation Loop
A background Rust thread (tokio task) mirrors the PTY output buffer.
- **Buffer Window**: Maintains the last 2048 bytes of terminal context.
- **Pattern Matcher**: A library of regex patterns for "blocking questions" (`[y/N]`, `Password:`, `Confirm?`).

### 2. Decision Engine (Ollama)
When a pattern is matched, the context is sent to a local **Ollama** instance.
- **API Endpoint**: `POST http://localhost:11434/api/generate`
- **System Prompt**: Specialized to return single-action responses or suggested inputs.
- **Safety**: "Destructive" actions (e.g., `rm`, `git push --force`) require user confirmation in the **AIDecisionLog** UI.

### 3. Noise Reduction (Hugging Face)
For heavy terminal output, a small local **Hugging Face** model (e.g., a T5-based summarizer or a custom filter) strips away progress bars and ASCII noise before sending context to the LLM.

---

## 📅 Milestone Tracking 🚀

- **Phase 1**: Rust PTY Bridge & Session Manager (COMPLETED ✅)
- **Phase 2**: xterm.js Frontend & 3-Column UI (COMPLETED ✅)
- **Phase 3**: AI Driver & Ollama Integration (IN PROGRESS 🏗️)

