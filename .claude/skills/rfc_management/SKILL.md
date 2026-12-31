description: Managing RFC proposals, project roadmap, and granular task tracking for xuanwu (玄武).
---

# RFC and Task Management Skill 🛠

This skill leverages the project's Request for Comments (RFC) system, `ROADMAP.md`, and `TASK_TRACKING.md` to ensure structured feature development and task visibility.

## 📝 Lifecycle of an RFC

An RFC (Request for Comments) is a formal proposal for a feature or architectual change.

1.  **Creation**:
    - **One RFC = one concern.** Do not grow a single “mega” RFC for unrelated features. Full rules: `docs/rfc/0007-rfc-authoring-policy.md` + index **`ROADMAP.md`** (RFC section).
    - For a **new** topic or contract, create **`docs/rfc/NNNN-short-slug.md`** with the **next free number** and add a row to **`ROADMAP.md`** (both Function → RFC and RFC list tables where appropriate).
    - New RFCs are created in `docs/rfc/` following the naming convention `XXXX-name.md` (e.g., `0008-notification-bridge.md`).
    - RFCs _must_ include:
        - **Summary**: Brief overview.
        - **Motivation**: Why the change is needed.
        - **Technical Details**: Architecture, libraries (e.g., Tauri, Ollama), implementation steps.
        - **Tasks**: Explicitly list sub-tasks.
        - **Status**: (Draft | Under Review | Approved).

2.  **Updating Tracking**:
    - Every RFC must be reflected in `ROADMAP.md` (milestones) and `TASK_TRACKING.md` (granular tasks).
    - Status changes in the RFC should trigger updates in these files.

3.  **Completion**:
    - Once implemented, the implementation is verified.
    - The RFC file is moved from `docs/rfc/` to `docs/rfc/completed/`.
    - `ROADMAP.md` and `TASK_TRACKING.md` are updated to reflect the completion.

4.  **Rejection**:
    - If a proposal is rejected or superseded, the RFC file is moved to `docs/rfc/rejected/`.
    - Relevant tasks in `TASK_TRACKING.md` are canceled or removed.

## 📈 Roadmap Management

The `ROADMAP.md` provides a high-level vision of the project's milestones. It should be updated whenever a new RFC is approved or a milestone is reached.

- **Milestones**: Group RFCs into logical stages (e.g., Phase 1: Core UI, Phase 2: AI Driver).

## 📋 Task Tracking

The `TASK_TRACKING.md` is the "source of truth" for the current state of work. It links RFC tasks to their actual status.

- **To Do**: New or pending tasks.
- **In Progress**: Active work marked with a `(CURRENT)` tag.
- **Done**: Completed tasks.

---

### Implementation Principle

Always refer to this skill before starting a new feature to ensure the RFC process is followed accurately.
