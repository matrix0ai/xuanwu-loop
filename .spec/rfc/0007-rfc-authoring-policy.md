# RFC 0007: RFC Authoring & Change Policy (No Mono-RFCs)

- **Status**: Draft
- **Created**: 2026-03-29
- **Revision**: 0.2

### Revision 0.2 — 2026-10-03

- Update project identity references to **Baize**; legacy `xuanwu` names remain when they identify compatibility contracts.

---

## 📖 Summary

This RFC defines **how** we write and extend Request for Comments in **Baize**. It is **meta**: it does not specify product behavior itself. Goal: every **user-facing request**, **architectural fix**, or **new contract** (API, persistence, agent semantics) is **traceable** in a **small, focused** RFC—**not** folded into a single growing “mega” document.

---

## 🎯 Rules

### 1. One RFC = one concern

A concern is a coherent slice someone can **review**, **implement**, and **test** without dragging unrelated topics (e.g. don’t mix PTY IPC, LLM HTTP, and task queue orchestration in one file).

### 2. Prefer **new** RFC over reuse when the topic is new

When a feature or fix introduces a **new** topic not owned by an existing RFC:

- Create **`docs/rfc/NNNN-short-slug.md`** with the **next free number**.
- Add a row to **`ROADMAP.md`** (RFC index tables).
- Cross-link from older RFCs only with *See RFC NNNN*—don’t paste full duplicate spec.

When the change **only** refines an **existing** concern already covered by RFC *XXXX*:

- Edit **that** RFC: bump **Revision**, add a dated changelog line or short new section.
- Do **not** attach the change to a different RFC for convenience.

### 3. No mono-RFC growth

**Forbidden** for ongoing work:

- Append unrelated sections to “whatever RFC is already long”.
- Turn **0001** (or any core doc) into a dumping ground for every new idea.

If one RFC file grows so it clearly spans **multiple concerns**, **split**:

- Extract sections into new numbered RFCs.
- Leave the original with a thin summary + **index** pointers (see **0001** as pattern).

### 4. Map requests and fixes to documents

| Change type | RFC action |
| :--- | :--- |
| New behavior / feature area | **New** RFC (or revise owning RFC if same area) |
| Public contract (events, commands, file schema) | **New** or **revise** the RFC that **owns** that contract |
| Pure bugfix, no contract change | Optional: `TASK_TRACKING` only; RFC optional |
| User explicitly asks for spec coverage | **New** or **revise** per table above—always leave a paper trail |

### 5. Language & structure

- Match existing RFC style: Status, Summary, scoped sections, **Implementation status** where useful.
- Keep each RFC **readable in one sitting**; if longer than ~**200–300** lines, consider splitting.

---

## 📚 Canon

The live **index** of topic → RFC is **`ROADMAP.md`** (RFC section). This policy (0007) is referenced from there.

---

## 📅 Implementation

This meta-RFC is **process**; “implementation” = contributors follow it when adding `docs/rfc/*.md`.
