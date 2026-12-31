# RFC 0004: Persistence — Workspace `.xuanwu/` & Global `~/.xuanwu/`

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.3 (Point to RFC 0006 for LLM semantics — this RFC only *stores* values)

> **Pending change (Draft):** RFC 0013 replaces `task.toml` with `task.json`; RFC 0017 adds `~/.xuanwu/repos.json`. The text below describes current behavior until then.

---

## 📖 Summary

**xuanwu (玄武)** uses two persistence layers:

1. **Per-workspace** **`<workspace>/.xuanwu/`** — project metadata, tasks, and *which* CLI/LLM provider the workspace prefers.
2. **Global** **`~/.xuanwu/settings.toml`** — machine-wide defaults for **LLM endpoints** (oMLX / Ollama URLs, optional API keys, default model names) and **last opened workspace** pointer.

**Semantic details** of LLM bases, Bearer usage, health probes, and env names — **RFC 0006**. **AI Driver** behavior — **RFC 0005**. **RFC index** — **RFC 0001**.

Environment variables, when set, **override** the global file for the corresponding keys (canonical list: **RFC 0006**).

---

## 🏗 Per-workspace: `<workspace>/.xuanwu/`

Created during PTY spawn / onboarding as needed.

### Files

#### `session.json`

PTY session metadata (example):

```json
{
  "session_id": "main",
  "created_at": "2026-03-29T01:32:00+00:00",
  "cwd": "/path/to/project"
}
```

#### `task.toml`

Task panel state is serialized to **TOML** (implementation uses `task.toml`, not `tasks.json`). **On-disk root shape:** a table with key **`tasks`** (array of task objects; camelCase fields per serde), because the Rust `toml` crate cannot serialize a bare root-level array. **Task record fields, states, and runner semantics** — **RFC 0009** (queue + refine + inject).

#### `settings.toml`

Workspace preferences; edited by **工作区设置** and onboarding.

```toml
# xuanwu workspace settings
# preferred_cli: auto | cursor | claude | codex | shell
# llm_provider: auto | omlx | ollama

preferred_cli = "auto"
llm_provider = "auto"
```

| Key | Meaning |
| :--- | :--- |
| `preferred_cli` | Order / choice for spawning agent CLIs (`auto` → Cursor → Claude → Codex, then shell). |
| `llm_provider` | Which local backend family to try first for the AI Driver (`auto` prefers oMLX then Ollama, configurable). |

**ENV overrides** (runtime only; file still saved from UI):

- `XUANWU_PREFERRED_CLI` — overrides effective `preferred_cli`.
- `XUANWU_LLM_PROVIDER` — overrides effective `llm_provider`.

---

## 🌐 Global: `~/.xuanwu/settings.toml`

Single file for **user-wide** xuanwu options. **Primary** editing is **in-app** (`GlobalSettingsPanel` / shared LLM form; see **RFC 0008**). The Tauri command **`open_global_xuanwu_settings`** may still create the default file and open it in the OS default handler for power users; the UI no longer depends on it for LLM fields.

### Schema (implemented)

All optional except evolution of `last_workspace`:

```toml
# camelCase keys in JSON API map to snake_case in TOML via serde

last_workspace = "/path/to/last/project"

# oMLX (OpenAI-compatible)
omlx_url = "http://127.0.0.1:8989"
omlx_api_key = "..."       # optional Bearer
omlx_model = "..."       # optional default model id

# Ollama
ollama_url = "http://127.0.0.1:11434"
ollama_api_key = "..."   # optional (e.g. gateway)
ollama_model = "..."     # optional default model name
```

**Tauri commands**: `get_global_settings`, `save_global_settings` (merge: only provided fields update; empty string clears a field).

**LLM env overrides** (take precedence over this file):

- oMLX: `XUANWU_OMLX_URL`, `XUANWU_OMLX_API_KEY`, `XUANWU_OMLX_MODEL`
- Ollama: `XUANWU_OLLAMA_URL`, `XUANWU_OLLAMA_API_KEY`, `XUANWU_OLLAMA_MODEL`
- Auto-approve threshold: `XUANWU_AI_DRIVER_AUTO_APPROVE_MIN_CONFIDENCE`

---

## 🛠 Feature matrix

| Feature | Scope | Description |
| :--- | :--- | :--- |
| Auto-init | Workspace | `.xuanwu/` created when spawning PTY / saving settings. |
| Tasks sync | Workspace | `save_workspace_data` / `get_workspace_data` ↔ `task.toml`. |
| Workspace settings | Workspace | `get_workspace_settings` / `save_workspace_settings` + ENV merge for effective values. |
| Global LLM + last workspace | Global | `get_global_settings` / `save_global_settings`; UI fieldsets + **open global TOML** button. |
| Secrets | Global / env | API keys in plaintext TOML or env; prefer env for shared machines. |

---

## 📅 Implementation status

1. Workspace `settings.toml` with `llm_provider` + ENV overrides — implemented.
2. Global `~/.xuanwu/settings.toml` with oMLX / Ollama fields — implemented.
3. `task.toml` persistence — implemented (`tasks.json` in earlier sketch superseded).
4. **Recovery**: optional future prompt to restore last workspace from `last_workspace`.
