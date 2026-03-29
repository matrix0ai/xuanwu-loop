# RFC 0005: AI Driver Agent — Observation, Decisions, Task Queue & Log

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.1

---

## 📖 Summary

The **AI Driver** is a **specialized agent** layered on the PTY pipe (RFC 0001). It **continuously observes** terminal output, **infers** what the running CLI is asking for, and **decides** how to **respond** (keystrokes / confirmation) to **automate** interactive flows—always streaming human-readable state to the **AI Driver log** so the user sees **what it is doing now**.

A **task manager** feeds the same agent: new tasks enter a **queue**; the runner **pops FIFO**; for each task it **uses an LLM to refine** the instruction into concrete terminal input; injects that into the **current** PTY; then **auto-drive** keeps watching until the task completes or yields. **Manual** requests typed in the rich input follow the **same** observation/decision path—**one** watcher, **one** log.

**LLM transport** (oMLX / Ollama URLs, auth, model selection) is **RFC 0006**. **Persistence** for tasks and settings is **RFC 0004**.

---

## 🎯 Agent model

```text
┌─────────────────────────────────────────────────────────────┐
│  Terminal output stream (PTY reader thread, RFC 0001)        │
└───────────────────────────┬─────────────────────────────────┘
                            ▼
┌─────────────────────────────────────────────────────────────┐
│  Perception: buffer tail + optional regex / heuristics       │
│  ("blocked?", "confirm?", "password?", risk classes)          │
└───────────────────────────┬─────────────────────────────────┘
                            ▼
┌─────────────────────────────────────────────────────────────┐
│  Policy + LLM: structured decision (approve, keys, wait…)     │
│  (backends & prompts: RFC 0006 + this RFC’s task contract)    │
└───────────────────────────┬─────────────────────────────────┘
                            ▼
┌─────────────────────────────────────────────────────────────┐
│  Actuation: write PTY stdin / enqueue sub-steps               │
└───────────────────────────┬─────────────────────────────────┘
                            ▼
┌─────────────────────────────────────────────────────────────┐
│  Telemetry: emit `ai_driver_msg` → AI Driver log (always)    │
└─────────────────────────────────────────────────────────────┘
```

**Invariant**: whether the user **started a queued task** or **manually** sent a one-off prompt, the **same** observation loop runs and the **AI Driver log** always receives **status / thought / action** lines (not only on errors).

---

## 📋 Task manager & queue

### States (normative target)

| State | Meaning |
| :--- | :--- |
| `queued` | Waiting for runner; FIFO order. |
| `running` | Task popped; refinement + injection done or in progress; auto-drive active for this task. |
| `done` | Success terminal condition (heuristic or user ack). |
| `cancelled` | User or policy aborted. |

### Pipeline (normative)

1. **Enqueue** — user adds task; persisted (RFC 0004, `task.toml`).
2. **Dequeue** — when no higher-priority `running` task (or parallel policy allows), pop **first** `queued`.
3. **Refine** — LLM turns *task title + optional notes + workspace context* into **safe, concrete** shell/agent lines (and short rationale).
4. **Inject** — send refined input to **current** PTY (`p_input` / backend write path).
5. **Auto-drive** — AI Driver continues **perception → decision → actuation** until task `done` / `cancelled` / timeout.
6. **Log** — every material step emits **`ai_driver_msg`** (`LLM_PENDING`, `AUTO_APPROVE`, errors, task id).

*Implementation note*: today the UI persists tasks but **full queue runner + refine step** may be partially stubbed; this RFC is the **target** contract.

---

## 🖥 AI Driver log (UX contract)

- **Location**: main column, below terminal (implemented).
- **Content**: chronological **`ai_driver_msg`** entries—**always watch**, not only on regex match (target: heartbeat / “idle watching”, task phase changes, LLM summaries).
- **Payload** (evolvable): `thought` (human-readable), `action` (machine tag), optional `backend`, `autoReplied`, future `taskId`, `phase`.

---

## 🔁 Debounce & safety

- **Debounce** between expensive LLM calls per session (e.g. ~4s) to avoid storms on noisy TUIs.
- **Confidence gates** for auto-sending destructive confirmations (see RFC 0006 for numeric threshold env).
- **Regex / pattern library** for “blocking question” detection—expand per hosted CLI (RFC 0002 for Claude-specific prompts).

---

## Implementation snapshot (vs this spec)

The code today implements **regex-triggered** LLM decisions and **`y\n` auto-reply** above a confidence threshold (**RFC 0006**). **Task refine + FIFO runner + continuous “always watching” log lines** are **specified in this RFC** as the next evolution of the same agent.

---

## 📅 Implementation status

| Area | Status |
| :--- | :--- |
| PTY observation + `ai_driver_msg` | Partial / MVP |
| Confirmation regex + LLM JSON decision | Implemented (MVP) |
| Task queue FIFO + LLM refine + inject | **Specified** — implement next |
| AI log always-on (idle + task phases) | **Specified** — implement next |
