# xuanwu RFCs — one document per topic

**Policy**: how to add or split RFCs → **[RFC 0007 — Authoring & change policy](./0007-rfc-authoring-policy.md)**  
**Rule of thumb**: a **new ask** or **architectural fix** gets **its own RFC** (or a **revision** of the RFC that already owns that topic)—**never** inflate one file into a mono-spec.

| ID | Title | Scope |
| :--- | :--- | :--- |
| [0001](./0001-core-architecture.md) | Core shell | PTY session manager, core IPC, layout pointer |
| [0002](./0002-claude-cli-integration.md) | Claude CLI | Claude/Code TUI, regex, automation hooks |
| [0003](./0003-tauri-mcp-server.md) | MCP server | Debug bridge, tools |
| [0004](./0004-workspace-persistence.md) | Persistence | `.xuanwu/` workspace + global `settings.toml` |
| [0005](./0005-ai-driver-agent.md) | AI Driver agent | Observe/decide/act, task queue, AI log |
| [0006](./0006-local-llm-backends.md) | Local LLM | oMLX OpenAI-compat, Ollama, auth, health |
| [0007](./0007-rfc-authoring-policy.md) | RFC policy | One concern per doc; when to create vs revise; no mono-RFC |
