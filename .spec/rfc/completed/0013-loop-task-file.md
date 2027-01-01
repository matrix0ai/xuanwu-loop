# RFC 0013: Task file, loop count and schedule (child of 0012)

**Status:** Implemented

**Parent:** [0012](0012-loop-manager.md)

## Summary

`.xuanwu/task.json` lists the tasks to run. Each task may set how many loops (runs) it gets and a schedule.

## Problem

Tasks live in `.xuanwu/task.toml`, have no loop count, and run only once.

## Goals

One hand-editable JSON file that says what runs, how many times, and how often.

## Non-goals

How the screen is judged (RFC 0014). Cron expressions. Running while the app is closed.

## Design

```json
{
  "tasks": [
    { "id": "fix-lint", "title": "Fix all lint errors", "status": "queued", "maxLoops": 5 },
    { "id": "deps", "title": "Check outdated dependencies", "status": "queued", "every": "1d" }
  ]
}
```

| Field | Meaning |
| :--- | :--- |
| `maxLoops` | Positive integer, default 1. One loop is one whole run of the task. A finished task returns to `queued` until it has had that many runs. |
| `every` | Optional. `<n>m`, `<n>h` or `<n>d`. Absent means run once. |
| `lastRunAt` | Written by the app when a run starts. ISO-8601. |
| `loopsUsed` | Runs started. Written by the app. |
| `inputsSent` | Inputs sent in the current run. Written by the app. |
| `memory` | The Xuanwu agent's notes (RFC 0014). |
| `blockedReason` | Why the task waits for the user. |
| `source` | `user` or `mcp` (RFC 0018). |
| `everyPending` | A schedule an MCP caller asked for, not active until the user confirms. |
| `status` | RFC 0009 states plus `blocked`. |

Other RFC 0009 fields are unchanged.

A scheduled task is due when `lastRunAt` is absent or `lastRunAt + every` has passed. A finished scheduled task returns to `queued`. Missed periods run once, not once per period. A `blocked` task pauses the queue of its project until the user chooses Continue or Cancel (RFC 0014). `every` spaces the runs. With `every` and no `maxLoops` the task repeats until cancelled. Each new run keeps `memory`. The app checks for due tasks every 60 seconds.

The runner takes the first due `queued` task in file order. One task runs at a time.

Migration: if `task.json` is absent and `task.toml` exists, read the TOML, write the JSON, keep the TOML. A file that does not parse stops the queue with an error and is never overwritten.

### Task 1

`task_runner.rs`: load and save `task.json`, new fields, migration. Unit tests for round trip and migration.

### Task 2

`task_runner.rs`: due-task selection and the 60 second timer. Unit tests for the due rule with a fixed clock.

### Task 3

`TaskComposer.tsx` and `lib.rs` workspace data commands: show loops, schedule and `blocked`.

## Acceptance

A task with `"every": "1m"` runs again about a minute after it finishes. An existing `task.toml` workspace keeps its tasks.
