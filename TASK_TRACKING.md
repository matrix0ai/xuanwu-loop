# Task Tracking 📋

This document tracks the granular progress of tasks linked to RFCs and the overall roadmap.

---

## 🏗 In Progress
- **RFC 0001: Core shell (PTY / IPC)** — see `docs/rfc/README.md`
  - [x] Rename project to `xuanwu (玄武)`
  - [x] Draft narrow-scope core RFC (split from mono doc)
  - [ ] Initialize Tauri PTY with `portable-pty` (NEXT)
- **RFC 0005: AI Driver agent** — task queue + refine + always-on log
  - [ ] FIFO runner + LLM task refinement → PTY inject
  - [ ] AI Driver log: idle / phase telemetry (not only on regex)
- **RFC 0006: Local LLM backends**
  - [x] oMLX + Ollama MVP in app
- **Cursor CLI (first integration pass)**
  - [x] PTY spawn order: Claude → Cursor → Codex → default shell (`apps/desktop`)
  - [ ] Cursor-specific prompt / TUI handling in AI Driver
- **RFC 0002: Claude CLI Integration**
  - [x] Draft Claude CLI Engineering Spec
  - [ ] Implement Regex-based prompt interception
  - [ ] Build the Ollama-Claude interaction bridge
- **Codex CLI**
  - [ ] RFC or engineering note for `codex` PTY + Driver patterns
- **RFC 0003: Tauri MCP Server**
  - [x] Draft Tauri MCP RFC
  - [x] Initialize `packages/mcp` with SDK
  - [ ] Connect MCP server to the Tauri metadata bridge (NEXT)

---

## 📝 To Do
- **RFC 0001: Project Initialization**
  - [ ] Initialize Tauri boilerplate
  - [ ] Configure `tauri.conf.json`
- **RFC 0002: UI Component Architecture**
  - [ ] Define 3-column layout components
  - [ ] Integrate `xterm.js`
- **RFC 0003: AI Automation Driver**
  - [ ] Integrate Ollama
  - [ ] Setup Hugging Face noise reduction pipeline

---

## ✅ Completed
- None (Initializing project...)
