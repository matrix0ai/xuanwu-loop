# xuanwu (玄武) Roadmap 🚀

xuanwu (玄武) is a specialized terminal shell designed to host AI coding CLIs in a PTY, leveraging xterm.js for per-project rendering. It aims to automate agent workflows using Hugging Face for noise reduction and Ollama for smart pattern detection.

---

## 🏗 High-Level Architecture
- **Framework**: Tauri (cross-platform desktop app)
- **UI Components**:
  - **Left**: File tree (top) & Git status (bottom)
  - **Middle**: AI agent terminal (top) & AI Driver log (bottom)
  - **Right**: Task list & Rich input (for adding tasks and referencing files)
- **AI Core**:
  - Hugging Face for processing terminal output/noise reduction.
  - Ollama for decision-making and pattern recognition to drive hosted CLIs (Cursor CLI, Claude, Codex, …).

---

## 📍 Milestones

### 1. Project Initialization & Structure
- [ ] Initialize Tauri project
- [ ] Set up RFC and task tracking system (CURRENT)
- [ ] Define basic PTY integration

### 2. Claude CLI Integration (xuanwu-driver)
- [ ] Initialize Rust `portable-pty` for Claude binaries
- [ ] Implement Regex library for Claude interactive prompts
- [ ] Connect Ollama decision engine for auto-approval

### 3. Cursor CLI Integration (xuanwu-driver)
- [ ] Document and verify `cursor` on `PATH`; PTY spawn & resize for Cursor agent TUI
- [ ] Regex / AI Driver hooks for Cursor CLI prompts (shared with other CLIs where possible)
- [ ] Connect Ollama decision engine for auto-approval

### 4. Codex CLI Integration
- [ ] Host `codex` (or equivalent) in PTY with same SessionManager contract as Cursor / Claude
- [ ] Prompt interception patterns for Codex-specific blocking UI

### 5. Tauri MCP Server (Debug & Logic)
- [x] Draft RFC 0003
- [x] Build `@xuanwu/mcp` package
- [ ] Connect the MCP logic to the Rust SessionManager
- [ ] Implement `inspect_pty_buffer` tool for AI debugging

### 6. Core UI Implementation
- [ ] Implement 3-column layout
- [ ] Integrate xterm.js for the agent terminal
- [ ] Build the file tree and Git status sidebar

### 7. AI Automation Driver
- [ ] Integrate Ollama for local intelligence
- [ ] Implement Hugging Face noise reduction pipeline
- [ ] Create the "AI Driver" to automate terminal commands


---

## 📈 Long-Term Vision
- Support for multiple AI backends in priority order: **Claude CLI**, **Cursor CLI**, **Codex CLI**, then others (e.g. Gemini)
- Advanced agentic code driving capabilities.
