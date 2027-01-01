# RFC 0011: Task Panel — Rich Composer, `@` File References, Keyboard Submit

**Status:** Implemented
- **Created**: 2026-03-29
- **Revision**: 0.3 (`references[]` + P-REFINE alignment)


---

> **Closing note (2026-12-31):** `references` are typed to the CLI as written; there is no `P-REFINE` step. Tasks are stored in `task.json` (RFC 0013).

## 📖 Summary

This RFC specifies the **task panel bottom composer** UX: a **richer** input than a plain one-line field, **`@` references** to workspace files (including a **“current file”** shortcut), and **Cmd/Ctrl+Enter** to **enqueue** a task in one gesture. It **does not** redefine the backend queue runner — that remains **[RFC 0009](../rejected/0009-task-queue-refine-pty.md)**.

---

## 🎯 Motivation (why not only RFC 0009?)

| Topic | Where it lives today | Gap |
| :--- | :--- | :--- |
| FIFO queue, idle dequeue, refine, inject, `save_workspace_data` → runner | **RFC 0009** | Covered. |
| Three-column shell layout, “task list + rich input” mentioned at high level | **RFC 0001** | Layout only; **no** composer interaction model. |
| `title` / `notes` for **P-REFINE** | **RFC 0009** / **0010** | **No** normative UI for how `notes` are authored, file context, or keyboard shortcuts. |

Without this RFC, **product expectations** (rich box, `@`, Cmd/Ctrl+Enter) are **implementation details** only — risky for cross-platform parity and testing.

---

## 🧭 Scope

### In scope

1. **Composer** — Multiline input; **Cmd/Ctrl+Enter** submits (enqueue new task); **Enter** and **Shift+Enter** insert a newline.
2. **`@` references** — User can insert **workspace-relative paths** to files (and optionally folders) so **P-REFINE** receives explicit context. Minimum MVP:
   - Typing **`@`** opens a **filterable list** of paths under the workspace root (reuse or mirror sidebar file listing semantics).
   - **`@`** + **current file**: If the UI tracks an **active file path** (e.g. last selected node in the file tree), a dedicated action (e.g. `@` then *Current file* or a default chip) inserts that path.
3. **Serialization into the task record** — Either:
   - **A (MVP):** Encode references as plain text inside **`notes`** using a stable, documented pattern, e.g. lines `ref: relative/path` under a `---refs---` marker; or
   - **B (preferred long-term):** Optional **`references: string[]`** field on the task record (workspace-relative POSIX paths), persisted alongside **RFC 0004** / **0009** `task.toml` shape; **P-REFINE** prompt assembly joins `notes` + `references` (see **Implementation phases** below).

### Out of scope

- Changing **P-REFINE** JSON schema (**RFC 0010**) — still `{ lines, rationale }`; only the **prompt context** grows.
- Full **WYSIWYG** Markdown editor in v1 (may use `contenteditable` or a lightweight editor later; v1 may stay **textarea + `@` overlay**).
- Multi-workspace or multi-window task routing (**RFC 0009** single `running` per session invariant unchanged).

---

## ⌨️ Normative interaction

| Input | Behavior |
| :--- | :--- |
| **Cmd/Ctrl+Enter** | **Submit**: parse composer → new **`queued`** task (same rules as today: first line `title`, rest `notes` + embedded refs), persist, then rely on **RFC 0009** runner trigger (see §Alignment). |
| **Enter** | Newline in composer (does not submit). |
| **Add Task** button | Same as Cmd/Ctrl+Enter (optional duplicate affordance). |

Accessibility: composer **MUST** expose a label / `aria-describedby` hint that documents Cmd/Ctrl+Enter vs Enter.

---

## 📎 `@` reference model

1. **Path form:** References are **relative to workspace root** (same `cwd` as PTY / **RFC 0004** workspace open path). Normalization: POSIX-style segments; no `..` segments that escape the workspace (reject or strip in UI).
2. **Current file:** Component state **`activeFilePath`** (optional `string | null`) updated when user selects a file in the tree (or opens a file — exact source is implementation-defined but **MUST** be documented in code).
3. **Refine payload:** Runner / **`build_refine_prompt`** **SHOULD** append a short block listing referenced paths so the local LLM can bias commands (e.g. `git diff path`).

---

## 🔗 Alignment with RFC 0009 (idle run + next task)

**Normative backend contract** (already specified in **0009**):

- Runner runs after: **(1)** new `queued` task persisted, **(2)** `running` → `done` | `cancelled`, **(3)** PTY ready retry.
- **`save_workspace_data`** (Rust) **MUST** invoke **`spawn_dispatch_if_idle`** after writing `task.toml` — this is what makes **“no running task → start immediately”** and **“done → pick next”** work once the UI persists.

**UI contract (this RFC):**

- After Cmd/Ctrl+Enter, the client **MUST** persist tasks (same path as today: `save_workspace_data` / debounced sync) so the runner is scheduled **without** requiring a separate **Execute** click — **Execute** may remain as a **manual retry** only if desired, but **MUST NOT** be the only path to start an idle queue.

---

## 📦 Task record extension (optional, Phase B)

When implementing **B**:

| Field | Type | Notes |
| :--- | :--- | :--- |
| `references` | `string[]`, optional | Workspace-relative paths; empty or omitted means none. |

**RFC 0009** task table remains the source for **`title` / `notes` / status**; **0011** adds optional columns. Revision note in **0009** when `references` lands.

---

## 📅 Implementation phases

| Phase | Deliverable |
| :--- | :--- |
| **P0** | Cmd/Ctrl+Enter submit; persist → auto-dispatch per **0009**; hide or repurpose **Execute** if redundant. |
| **P1** | `@` picker + insert path string into `notes` (MVP **A** serialization). |
| **P2** | `activeFilePath` + “current file” quick ref; optional **`references`** array (**B**) + refine prompt uses it. |

---

## 📅 Implementation status

| Item | Status |
| :--- | :--- |
| Multiline composer + Add Task | **Shipped** (`TaskComposer.tsx`) |
| Cmd/Ctrl+Enter enqueue + `save_workspace_data` → idle runner (RFC 0009) | **Shipped**（无需再点主按钮启动空闲队列） |
| Manual queue retry（原 Execute） | **Shipped**（「Retry queue」次要按钮） |
| `@` path picker + `list_workspace_paths_for_picker` | **Shipped** |
| `activeFilePath` +「@当前文件」 | **Shipped**（侧边栏点击文件） |
| `references[]` on disk + `build_refine_prompt` 合并 | **Shipped**（`TaskRecord.references`，`taskReferences.ts` 从 `@` 同步） |

---

## 🗂 Implementation map (code ↔ this RFC)

| Area | Location | Notes |
| :--- | :--- | :--- |
| Composer UI | `apps/desktop/src/components/TaskComposer.tsx` | Multiline textarea; **not** Tiptap/Lexical — intentional MVP. |
| `@` context parse | `apps/desktop/src/lib/taskComposerAt.ts` | Pure helper + Vitest. |
| Path list IPC | `list_workspace_paths_for_picker` in `apps/desktop/src-tauri/src/lib.rs` | Caps ~600 paths; skips heavy dirs (`node_modules`, `target`, `.git`, …). |
| Active file | `apps/desktop/src/components/Sidebar.tsx` → `onActiveFileChange` | POSIX relative path via `workspaceRelativePath.ts`. |
| Enqueue + persist | `apps/desktop/src/App.tsx` | `parseNewTaskDraft`; `extractAtReferences` / `referencesFromTaskParts`; `useEffect` → `save_workspace_data` → RFC 0009 runner. |
| **Phase B `references[]`** | `task.toml` + Rust `TaskRecord` | 与标题/备注中的 `@` 同步；**P-REFINE** 在 `build_refine_prompt` 中追加引用列表。**MVP-A** 仍保留正文内联 `@`；结构化字段供模型偏置。 |

---

## 🔗 Relations

| RFC | Role |
| :--- | :--- |
| **0001** | Task panel placement; not composer detail. |
| **0004** | Persistence path for `task.toml`. |
| **0009** | Queue runner; **authoritative** for when dequeue runs. |
| **0010** | **P-REFINE** prompt; may extend context bundle when `references` exists. |

---

## Revision history

- **0.1** — Initial: rich composer, `@`, Cmd/Ctrl+Enter, alignment with 0009 runner triggers.
- **0.2** — Shipped rows + implementation map; MVP-A = inline `@path` in `notes` (Phase B `references[]` still open).
- **0.3** — Phase B: `references[]` persisted + `build_refine_prompt` context block; UI chips + `@` sync.
