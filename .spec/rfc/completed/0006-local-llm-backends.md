# RFC 0006: Local LLM Backends — oMLX (OpenAI-Compatible) & Ollama

**Status:** Implemented
- **Created**: 2026-03-29
- **Revision**: 0.1

---

## 📖 Summary

This RFC defines **only** how xuanwu talks to **local** inference services used by the **AI Driver** (RFC 0005): **oMLX**-style **OpenAI-compatible HTTP** and **Ollama** native HTTP. It covers **URLs**, **optional Bearer auth**, **model resolution**, **health probes**, and **configuration precedence**.

**Where values are stored** (TOML keys, workspace `llm_provider`) is **RFC 0004**. **When** calls happen is **RFC 0005**.

---

## ⚙ Configuration precedence

For each tunable (base URL, API key, default model, auto-approve threshold):

```text
process environment variable  >  ~/.xuanwu/settings.toml  >  built-in default
```

Workspace **`<workspace>/.xuanwu/settings.toml`** field **`llm_provider`** only selects **provider order** (`auto` | `omlx` | `ollama`), not HTTP bases (see RFC 0004).

---

## 🧩 oMLX (OpenAI-compatible)

| Item | Detail |
| :--- | :--- |
| Typical base | Configurable; default in code (e.g. `http://127.0.0.1:8989`) |
| List models | `GET /v1/models` (optional Bearer) |
| Chat | `POST /v1/chat/completions` (non-streaming MVP) |
| Auth | Header `Authorization: Bearer <token>` when key present |

**Env**: `XUANWU_OMLX_URL`, `XUANWU_OMLX_API_KEY`, `XUANWU_OMLX_MODEL`  
**Global file keys** (RFC 0004): `omlx_url`, `omlx_api_key`, `omlx_model`

---

## 🦙 Ollama

| Item | Detail |
| :--- | :--- |
| Typical base | Configurable; default `http://127.0.0.1:11434` |
| List models | `GET /api/tags` (optional Bearer for gateways) |
| Chat | `POST /api/chat` (`stream: false` MVP) |
| Auth | Same Bearer pattern if key configured |

**Env**: `XUANWU_OLLAMA_URL`, `XUANWU_OLLAMA_API_KEY`, `XUANWU_OLLAMA_MODEL`  
**Global file keys**: `ollama_url`, `ollama_api_key`, `ollama_model`

---

## 🧠 Decision prompt contract (AI Driver MVP)

The model must return **only** JSON:

```json
{ "approve": true, "confidence": 0.92, "reason": "short string" }
```

**Threshold**: `XUANWU_AI_DRIVER_AUTO_APPROVE_MIN_CONFIDENCE` (default `0.9`). Task **refinement** prompts (RFC 0005) will use a **separate** schema in a later revision.

---

## ❤️ Health

Command **`ai_driver_llm_health`** probes:

- oMLX: `GET {base}/v1/models`
- Ollama: `GET {base}/api/tags`

UI may poll periodically for online/offline indicators.

---

## 📅 Implementation status

- oMLX + Ollama chat + auth + health: **implemented** (MVP).
- Separate refinement prompt schema for task queue: **future** (RFC 0005).
