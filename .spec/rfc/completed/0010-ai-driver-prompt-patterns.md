# RFC 0010: AI Driver — Prompt Contracts & Agentic Patterns

**Status:** Implemented
- **Created**: 2026-03-29
- **Revision**: 0.4 (`P-REFINE` + `references[]` context)

> **Changed by RFC 0014:** `P-REFINE` is no longer used, and there is no condense prompt: history is deduplicated in code. The decide prompt lives in `crates/loop-decider`.

---

> **Closing note (2026-12-31):** `P-REFINE` is removed (RFC 0014). `P-CONFIRM` and `P-MONITOR` still apply.

## 📖 Summary

The **AI Driver** uses **several distinct LLM interactions**, each with its own **prompt shape**, **output schema**, and **safety rules**. Treating them as named **agentic patterns** avoids ad-hoc prompt soup, makes telemetry and testing explicit, and keeps **RFC 0005** (loop + UX) separate from **how** each call constrains the model.

This RFC is **normative** for:

- **Pattern IDs** (`P-*`) and their mapping to common agentic idioms (policy gate, planner, monitor, …).
- **Contracts**: what context goes in, what JSON (or text) comes out, which parser runs, which gates apply.
- **Implementation rule:** production code **SHOULD** route every Driver-related LLM call through a **single** builder per pattern (see “Code anchors”); adding a pattern **requires** a row here and a revision bump.

**Related:** orchestration loop **RFC 0005**, backends **RFC 0006**, task refine **RFC 0009**, CLI-specific extensions **RFC 0002**.

---

## 🌀 Master loop (where patterns plug in)

xuanwu uses a fixed **Observe → Orient → Decide → Act** loop at the system level (**RFC 0005**):

| Phase | Responsibility | LLM? |
| :--- | :--- | :--- |
| **Observe** | PTY bytes → buffer tail, regex/heuristics, optional schedulers | Usually **no** |
| **Orient** | Classify situation (confirm? idle? task phase?) | Optional **patterns** `P-MONITOR` (target) |
| **Decide** | Choose **approve**, **refined lines**, or defer | **P-CONFIRM**, **P-REFINE**, future tools |
| **Act** | Write PTY / enqueue / emit `ai_driver_msg` | **no LLM** |

**Agentic pattern** in this document means: a **repeatable Decide (or Orient+Decide) template** with a **stable I/O contract**, not “one mega-prompt for everything.”

---

## 📋 Pattern catalog (normative)

### `P-CONFIRM` — Policy gate / reflex decision

| Field | Value |
| :--- | :--- |
| **Agentic idiom** | Safety **policy gate** on a single observation (approve vs hold). |
| **Trigger** | Heuristic match on incoming PTY chunk (MVP: confirmation regex in `lib.rs` reader). |
| **Context bundle** | `terminal_tail` (rolling buffer excerpt), `matched_line` (prompt fragment). |
| **System intent** | Model acts as **supervisor**: low temperature, conservative on destructive ops. |
| **Output schema** | JSON only: `approve: bool`, `confidence: f32` (0–1), `reason: string`. |
| **Parser** | `parse_decision_json` → `DriverDecisionJson`. |
| **Actuation** | If `approve && confidence >= threshold`, write `y\n` to PTY (MVP). |
| **Non-goals** | Must not emit shell command lines; must not replace **P-REFINE**. |
| ** Telemetry** | `LLM_PENDING` then outcome tags per **RFC 0005**. |
| **Code anchor (today)** | `build_decision_prompt`, `run_terminal_decision` in `ai_driver.rs`. |

### `P-REFINE` — Instruction refinement / plan-to-lines

| Field | Value |
| :--- | :--- |
| **Agentic idiom** | **Planner–translator**: natural-language task → **concrete, bounded** terminal inputs. |
| **Trigger** | Task runner dequeues a `queued` task (**RFC 0009**). |
| **Context bundle** | `title`, optional `notes`, safe `cwd` / workspace path optional `references: string[]` (**RFC 0011**) appended as a bullet list in the user message. |
| **System intent** | Produce **minimal, auditable** steps; prefer read-only probes before writes unless task explicitly requires mutation. |
| **Output schema** | JSON: `lines: string[]`, `rationale: string` (0009). |
| **Parser** | Dedicated refine parser (to implement with 0009). |
| **Actuation** | Inject `lines` via PTY writer (0009); then **P-CONFIRM** may handle subsquent confirms. |
| **LLM order** | **MUST** use `provider_attempt_sequence` — **oMLX before Ollama** when `auto`/`omlx` (**RFC 0006**). |
| **Telemetry** | `TASK_REFINE_*`, `TASK_INJECT` (0009). |
| **Code anchor** | `build_refine_prompt`, `run_task_refine`, `parse_refine_json` in `ai_driver.rs`; **not** merged into `build_decision_prompt`. |

### `P-MONITOR` — Situation sketch / phase signal

| Field | Value |
| :--- | :--- |
| **Agentic idiom** | Lightweight **state estimator** (“what is the UI asking now?”) without immediate actuation. |
| **Trigger** | Optional: same interval as idle heartbeat when **`XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT`** is truthy (**RFC 0005**)；每个 tick 对**每个**非空 PTY 缓冲各调用一次。 |
| **Context bundle** | PTY tail UTF-8 预览（`mcp_http::tail_preview_utf8`，最多约 4000 字符）+ 同一会话 **`ai_driver_msg` 摘要**（`ai_driver_log::recent_digest_for_session`，默认至多 12 条）。 |
| **Output schema** | **v1**（`schema_version` **必须为 1**）：`{ "schema_version": 1, "phase": "idle"\|"blocked"\|"streaming"\|"unknown", "hint": string, "confidence": 0..1 }`（`phase` 大小写不敏感，解析时校验）。 |
| **Parser** | `parse_monitor_json` → `MonitorJson`（`ai_driver.rs`）。 |
| **Actuation** | **None**；仅 `ai_driver_msg`（`action` 如 `P_MONITOR_OK` / `MONITOR_SKIP_EMPTY`）。 |
| **Code anchor** | `build_monitor_prompt`, `complete_monitor_with_fallback`, `run_monitor_check`；`idle_observe` 在启用 monitor 时 `block_on` 调用。 |

### `P-HOST-CLI-*` — Hosted CLI nuance (extension family)

| Field | Value |
| :--- | :--- |
| **Agentic idiom** | **Domain-specialized perception** — pattern library per CLI (Claude, Cursor, Codex). |
| **Trigger** | When `effective_preferred_cli` or buffer markers match host profile (**RFC 0002**). |
| **Context bundle** | Host-specific snippets + shared tail. |
| **Output** | May **reuse `P-CONFIRM` schema** or define a **host-local** JSON with an explicit `pattern: "P-HOST-CLI-claude-v1"` discriminator — **must** be documented under **RFC 0002** and cross-linked here. |
| **Rule** | Host prompts **SHOULD NOT** widen `P-CONFIRM` semantics silently; prefer a named sub-profile row in this RFC or in 0002 with a pointer. |

---

## 🧷 Design rules

1. **One call, one pattern** — A single chat completion **MUST NOT** mix schemas (e.g. confirm JSON + refine `lines` in one response).
2. **Named builders** — Each pattern has a **single** prompt assembly function (or const template + `format!`) in Rust; Magic strings scattered across modules are **discouraged**.
3. **Temperature** — `P-CONFIRM` / `P-REFINE` use **low** temperature (≤ 0.2) unless experimentally justified and documented.
4. **Fallback** — All patterns that hit HTTP LLM APIs use **RFC 0006** fallback order from `provider_attempt_sequence` unless the pattern doc explicitly overrides (none today).
5. **Versioning** — Breaking output schema changes → bump **Revision** here and add a migration note in code parsers.

---

## 📅 Implementation status

| Pattern | Code | Tests |
| :--- | :--- | :--- |
| `P-CONFIRM` | Implemented (`build_decision_prompt`, `run_terminal_decision`) | JSON parse tests exist |
| `P-REFINE` | Implemented (`build_refine_prompt` + optional `references`, `run_task_refine`, `parse_refine_json`) | `parses_refine_*`, `build_refine_prompt_*` |
| `P-MONITOR` | v1：`run_monitor_check` + digest（`recent_digest_for_session`）+ 可选空闲心跳 | `parses_monitor_*`、`build_monitor_prompt_*`、`recent_digest_*` |
| `P-HOST-CLI-*` | Partially covered by shared regex MVP; RFC 0002 expand | — |

---

## 🔗 Relations

| RFC | Role |
| :--- | :--- |
| **0002** | Host-specific triggers / libraries feeding **P-HOST-CLI-*** |
| **0005** | Master loop, debounce, `ai_driver_msg` |
| **0006** | Backend URLs, auth, provider order |
| **0009** | Owns **P-REFINE** actuation path |
| **0007** | If a **new** pattern is a new concern, prefer **revision** of this doc before scattering duplicates in other RFCs |

---

## Revision history

- **0.1** — Initial pattern catalog: `P-CONFIRM`, `P-REFINE`, `P-MONITOR`, `P-HOST-CLI-*`.
- **0.2** — `P-MONITOR` v1 schema + `parse_monitor_json`；与空闲心跳可选联用（`idle_observe`）。
- **0.3** — `P-MONITOR` 上下文增加同会话 `ai_driver_msg` digest（`recent_digest_for_session`）。
- **0.4** — `P-REFINE` 用户消息支持任务 `references[]`（RFC 0011/0009）；更新 code anchor 与测试表。

---

## Loop patterns (RFC 0014)

`P-CONDENSE` and `P-DECIDE` are implemented. `P-CONDENSE` (`condense` in `watch.rs`) asks the local model for at most 15 lines from a long history, as free text. `P-DECIDE` (`prompt` and `parse` in `crates/loop-decider`) asks a headless coding CLI for one JSON decision; the schema is in RFC 0014.
