# RFC 0009: Task Queue — Idle Dequeue, oMLX-First Refine, PTY Inject

**Status:** Superseded
- **Created**: 2026-03-29
- **Revision**: 0.4 (optional `references[]` on task record — **RFC 0011** Phase B)


---

> **Changed by RFC 0014:** the loop no longer refines. It types the task's title, notes and references into the CLI as the user wrote them. The `P-REFINE` text below is history.

> **Closing note (2026-12-31):** Superseded by 0014. Task storage and limits are in 0013; the task is typed as written, with no refine step.

## 📖 Summary

This RFC specifies the **executable task pipeline** left as a target in **RFC 0005**: users add **tasks** that sit in a **FIFO queue**; when **no task is `running`**, the runner **automatically** pops the next `queued` task, **refines** its instruction with a **local LLM** ( **oMLX first** when `llm_provider` is `auto` or `omlx`, per **RFC 0006** order), **injects** the refined input into the **active PTY** (RFC 0001), then cooperates with the existing **observation / auto-drive** loop (RFC 0005) until the task is **done** or **cancelled**.

**RFC 0005** keeps the **agent model**, perception/debounce, and log UX. **RFC 0009** is only the **queue + refine + inject + state transitions** contract so engineering can implement without ambiguity.

---

## 🧭 Scope

### In scope

- Task **record shape** (minimal fields) and **persistence** alignment with RFC 0004 (`task.toml` / workspace task blob).
- **States** and allowed transitions.
- **Runner rule:** at most **one** `running` task per PTY session (window label); **FIFO** among `queued`.
- **Refine** step: LLM prompt shape (normative minimum), output as **concrete lines to send** + rationale; backend order **MUST** use `provider_attempt_sequence(effective_llm_provider)` from **RFC 0006 / `ai_driver.rs`** (i.e. **`omlx` before `ollama`** when provider is `auto` or `omlx`).
- **Inject** step: write refined bytes to the **same** PTY writer path as `p_input` / session `writer`.
- **Telemetry**: material steps **SHOULD** emit `ai_driver_msg` with actionable tags (see below).

### Out of scope

- Replacing the **regex-based confirmation** MVP (still RFC 0005).
- Parallel tasks across **multiple** PTY sessions (future policy).
- Full **unsupervised** “task complete” detection (MVP may use user **Done** / **Cancel** + timeouts; heuristics may extend this RFC later).
- **Task panel composer UX** (rich input, `@` file refs, Shift+Enter) — **[RFC 0011](../completed/0011-task-input-rich-references.md)**.

---

## 📦 Task record (normative minimum)

| Field | Type | Notes |
| :---               | :--- | :--- |
| `id`               | string (UUID) | Stable identity. |
| `title`            | string | User-facing one-liner; primary refine input. |
| `notes`            | string, optional | Extra context for refine. |
| `status`           | `queued` \| `running` \| `done` \| `cancelled` | |
| `enqueuedAt`       | ISO-8601 string, optional | For ordering/debug. |
| `runStartedAt`     | ISO-8601 string, optional | Set when entering `running`. |
| `references`       | string[], optional (default `[]`) | Workspace-relative POSIX paths (**RFC 0011**); folded into **P-REFINE** user message. |

Persistence file and serialization **MUST** remain compatible with **RFC 0004** (`task.toml`); evolving the on-disk shape **requires** a revision note here and a migration strategy (even “bump + best-effort parse”). Omitted or missing `references` **MUST** deserialize as empty array.

---

## 🔁 State machine

```
queued ──(runner pops)──► running ──► done
   │                         │
   └──(user cancel)──────────┴──► cancelled
```

- **Single invariant:** at most **one** task in `running` per session.
- **Dequeue guard:** transition `queued → running` only if **no** other task is `running` for that workspace session.

---

## ⚙️ Runner algorithm (normative)

Triggered **after** any of:

1. A new task is **enqueued** (`queued`).
2. A `running` task moves to **`done`** or **`cancelled`**.
3. PTY session becomes **ready** and the queue was blocked only by “no session”. **Implemented:** `Terminal` 在 `spawn_session` 成功后 `invoke("try_run_task_queue")`；`task_runner` 在无 PTY 时**不**将任务标为 `running`，并节流发出 `TASK_QUEUE_WAIT_PTY`（见 §Telemetry）。

**Steps** for session `S`:

1. If any task is `running` for `S`, **stop** (idle runner).
2. Let `Q` be the ordered list of tasks with `status == queued` (FIFO by enqueue order; `enqueuedAt` **SHOULD** break ties).
3. If `Q` is empty, **stop**.
4. Pop head `T`. Set `T.status = running`, set `runStartedAt = now`. Persist.
5. **Refine:** Invoke pattern **`P-REFINE`** (**[RFC 0010](../completed/0010-ai-driver-prompt-patterns.md)**): dedicated prompt builder + JSON `{ lines, rationale }`; input includes **`title`**, **`notes`**, and optional **`references[]`** (RFC 0011) in the user message; use **`complete_with_fallback`** with **`provider_attempt_sequence(effective_llm_provider)`** — **no bypass** that prefers Ollama ahead of oMLX when `auto`/`omlx`.
6. **Inject:** Write refined **terminal input** to PTY for session `S`. **Implementation:** resolve `S` by label — prefer **`main`**, else first registered window label (sorted); matches `SessionManager` keys. If PTY was present at dequeue but **disappears before inject**, emit telemetry and **cancel** with reason (`task_runner.rs`).
7. **Cooperate** with RFC 0005 observation for confirmations until **user** marks `done` / `cancelled` or **timeout** (timeout values: optional env, default TBD in implementation).

---

## 🧠 Refine step (`P-REFINE`)

Normative pattern definition: **[RFC 0010](../completed/0010-ai-driver-prompt-patterns.md)** § `P-REFINE`. Below is the minimum payload contract (duplicated for runner readability).

### Input to the model (minimum)

- `title`, optional `notes`.
- Short **workspace path** / cwd (if safe).
- **Constraint text:** output must be **JSON** with fields:
  - `lines`: string[] — each non-empty string is sent as one logical inject line (implementation may join with `\n` or send sequentially).
  - `rationale`: string — human-readable; also logged.

### Output JSON (example)

```json
{
  "lines": ["git status", ""],
  "rationale": "Inspect repo state first."
}
```

Validation failures: do not inject; emit `ai_driver_msg` with `TASK_REFINE_PARSE_ERROR`; set task to `cancelled` or leave `running` for manual retry (implementation MUST document chosen policy).

---

## 📡 Telemetry (`ai_driver_msg`)

Recommended `action` tags (string) — **implemented** in `task_runner.rs` unless noted:

| Tag | Meaning |
| :--- | :--- |
| `TASK_QUEUE_WAIT_PTY` | `queued` work exists but **no PTY yet**; task stays queued; throttled emit to avoid log spam. |
| `TASK_RUNNER_ERROR` | `run_once` failed (e.g. `task.toml` I/O or parse); `thought` carries the error. |
| `TASK_REFINE_PENDING` | Refine LLM call started (`taskId` / `phase` when present). |
| `TASK_REFINE_OK` | Refine succeeded; includes rationale. |
| `TASK_REFINE_PARSE_ERROR` / `TASK_REFINE_LLM_ERROR` | Model output invalid or LLM call failed. |
| `TASK_INJECT` | Refine lines written to PTY. |
| `TASK_DONE` / `TASK_CANCELLED` | Terminal state from user or runner. |

Payload: optional `taskId`, `phase` on `AIDriverMsg` (camelCase to the webview). **`AIDriverLog`** hydrates from `get_ai_driver_state` on mount, then appends live `ai_driver_msg` events.

---

## 🔗 Relations

| RFC | Role |
| :--- | :--- |
| **0001** | PTY write path (`p_input`, session `writer`). |
| **0004** | Where tasks are stored (`task.toml`). |
| **0005** | Observation loop, debounce, confirmation auto-reply, log UX. |
| **0006** | oMLX / Ollama URL, auth, **`provider_attempt_sequence`** for refine. |
| **0011** | Task composer: `@` refs, keyboard submit; does **not** change runner rules here. |

---

## 📅 Implementation status

| Item | Status |
| :--- | :--- |
| UI enqueue + `task.toml` persistence | **Implemented** (`App.tsx`, `save_workspace_data`, `workspace_tasks_updated`) |
| Rust queue runner + refine + inject | **Implemented** (`task_runner.rs`, `P-REFINE` in `ai_driver.rs`) |
| `ai_driver_msg` task telemetry | **Implemented** (table above, incl. `TASK_QUEUE_WAIT_PTY`, `TASK_RUNNER_ERROR`) |
| Composer UX (`@`, Shift+Enter) | **RFC 0011** (orthogonal to runner) |

---

## Revision history

- **0.1** — Initial split from RFC 0005 queue/refine/inject target into implementable spec.
- **0.2** — Cross-ref **RFC 0011** for task input / `@` / Shift+Enter (out of scope for 0009 UX detail).
- **0.3** — Telemetry 表与 PTY 就绪 / 错误可观测性、`get_ai_driver_state` 对齐实现。
- **0.4** — Task record optional `references[]`; **P-REFINE** prompt includes referenced paths block.
