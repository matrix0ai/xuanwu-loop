# RFC 0012: Loop manager (Umbrella)

**Status:** Implemented

**Type:** Umbrella

## Summary

Xuanwu is a loop manager whose key capability is to **watch the screen and decide**. The Xuanwu agent, its decision agent, keeps watching the agent CLI running each task, remembers what it needs to, decides how to continue, and selects options in the CLI's menus on its own. Everything else serves this: tasks from `.xuanwu/task.json`, a tmux session for the CLI, and libghostty-vt to see its screen.

Judgement belongs to the Xuanwu agent, not to hardcoded rules. The only fixed limit is that anything not low risk goes to the user; the user's `maxLoops` sets how many times a task runs.

## Problem

The queue (RFC 0009) injects a task and stops. A user must mark it done before the next task starts.

## Goals

The umbrella closes when RFC 0013, 0014 and 0015 are Implemented: a listed task runs, continues, and ends without a click.

## Non-goals

Parallel tasks within one project (each project window runs its own loop, RFC 0017). Running while the app is closed.

## Children

| RFC | Concern |
|-----|---------|
| [0015](0015-loop-terminal-tmux.md) | tmux sessions and libghostty-vt screen state |
| [0014](0014-loop-xuanwu-agent.md) | Xuanwu agent: decisions via CLI runtime |
| [0013](0013-loop-task-file.md) | Task file, loops and schedule |

## Acceptance

All children meet their acceptance sections.
