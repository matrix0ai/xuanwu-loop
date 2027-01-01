# RFC 0018: Agent access through MCP and skill

**Status:** Implemented

## Summary

Other agents work with xuanwu through an MCP server and a skill: check status, add tasks and cancel them.

## Problem

`@xuanwu/mcp` (RFC 0003) only reads debug data: sessions, terminal buffer, driver log. No agent can queue work.

## Goals

An agent in any project can see what xuanwu is doing and hand it tasks.

## Non-goals

Remote access beyond this machine. Approving blocked actions through MCP.

## Design

Extend `packages/mcp` and the localhost bridge (`mcp_http.rs`). The bridge starts with the app, binds `127.0.0.1` on a free port, and writes port and a random token to `~/.xuanwu/bridge.json` (mode 0600). The MCP server reads that file, so no environment variables are needed. Every route except `/health` requires the token.

| Tool | Effect |
| :--- | :--- |
| `list_projects` | Known repos with state (RFC 0017). |
| `list_tasks` | Tasks of one repo with status, loops, schedule and blocked reason. |
| `add_task` | Append a `queued` task to the repo's `task.json` (RFC 0013): title, notes, `maxLoops`, `every`. It runs as soon as the queue is free; the project window opens if closed. |
| `cancel_task` | Cancel a queued or running task. |
| `get_task_log` | Xuanwu agent decisions for a task. |

The existing debug tools stay. Every tool takes a repo path that must already be in the repo list.

All writes go through the app, the only writer of `task.json`. If the app is not running, tools return that as an error.

Limits on callers: there is no tool to approve or unblock a blocked task, and none to edit `~/.xuanwu/approval.md`. Those stay with the user. Tasks added over MCP are marked with their source and shown in the task list. A task added over MCP may not set `every` unless the user confirms it in the app, so an agent cannot create permanent scheduled work on its own.

This limits the MCP surface only. An agent with shell access runs as the user and can edit those files directly.

Skill: `skills/xuanwu/SKILL.md` tells an agent when to hand work to xuanwu, how to write a task that runs unattended, how to check progress, and to report a blocked task to the user. Install instructions cover the MCP entry for Claude Code, Cursor and Codex.

### Task 1

`mcp_http.rs`: token file, write routes, repo check. Tests for missing token and unknown repo.

### Task 2

`packages/mcp/index.ts`: the tools above.

### Task 3

Write the skill and install instructions.

## Acceptance

From an agent session in another folder: add a task, watch it run and reach done or blocked. A call without the token is refused. An MCP task with `every` runs once, and repeats only after confirmation.
