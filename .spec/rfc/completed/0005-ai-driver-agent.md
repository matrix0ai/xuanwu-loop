# RFC 0005: AI Driver Agent — Observation, Decisions, Task Queue & Log

**Status:** Implemented
- **Created**: 2026-03-29
- **Revision**: 0.3 (task pipeline normative detail moved to **RFC 0009**)


---

> **Closing note (2026-12-31):** While a loop task runs, RFC 0014 replaces the regex auto-confirm. The refine step is removed. The rest applies outside loop tasks.

## 📖 Summary

The **AI Driver** is a **specialized agent** layered on the PTY pipe (RFC 0001). It **continuously observes** terminal output, **infers** what the running CLI is asking for, and **decides** how to **respond** (keystrokes / confirmation) to **automate** interactive flows—always streaming human-readable state to the **AI Driver log** so the user sees **what it is doing now**.

A **task manager** feeds the same agent: new tasks enter a **queue**; the runner **pops FIFO**; for each task it **uses an LLM to refine** the instruction into concrete terminal input; injects that into the **current** PTY; then **auto-drive** keeps watching until the task completes or yields. **Manual** requests typed in the rich input follow the **same** observation/decision path—**one** watcher, **one** log.

**LLM transport** (oMLX / Ollama URLs, auth, model selection) is **RFC 0006**. **Persistence** for tasks and settings is **RFC 0004**.

**Traceability:** User-visible “what does the app do?” ↔ RFC mapping lives in **`ROADMAP.md`** (section **Function → RFC**). Use that table before adding marketing text here.

**Prompts & agentic patterns:** Each LLM call uses a named pattern (`P-CONFIRM`, `P-REFINE`, …) with a fixed I/O contract — **[RFC 0010 — AI Driver prompt patterns](0010-ai-driver-prompt-patterns.md)**.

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

**Normative detail (states, runner algorithm, refine JSON, inject, oMLX-first refine order):** **[RFC 0009 — Task queue, refine, PTY inject](../rejected/0009-task-queue-refine-pty.md)**.

This section only summarizes intent:

- Tasks are **FIFO**; **one** `running` task per session.
- **Refine → inject** uses the **same** LLM provider order as confirmation decisions (**RFC 0006**): **oMLX first** when `llm_provider` is `auto` or `omlx`.
- **Auto-drive** after inject still uses the perception / decision loop below.

*Implementation note:* UI task list + persistence exist; **Rust runner + refine + inject** per **0009** is not implemented yet.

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
| PTY observation + `ai_driver_msg` | MVP + **环形缓冲**（`ai_driver_log`）+ 全量 `record_and_emit` |
| Confirmation regex + LLM JSON decision | Implemented；**宿主 CLI 附加 alternation**（`host_cli_patterns.rs`，RFC 0002 落点） |
| Task queue FIFO + LLM refine + inject | **RFC 0009** — Rust 已实现 |
| AI log always-on (idle + task phases) | **可选** `OBSERVE_HEARTBEAT`；**可选** `P-MONITOR` v1（`XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT` + 同间隔）；按需扩展 buffer 外信号 |
