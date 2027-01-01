---
name: xuanwu
description: Hand coding tasks to the xuanwu loop manager and check on them through its MCP tools. Use when the user asks to queue, schedule, delegate or check work in xuanwu.
---

# Working with xuanwu

xuanwu runs one loop per task: it types the task into a coding CLI, watches the screen, answers
prompts the user's approval policy allows, and stops to ask the user otherwise. It runs one task per
repo at a time, only while the app is open.

## Hand over work

1. `list_projects` gives the repos. A repo the user has not opened in xuanwu cannot be used.
2. `list_tasks` shows what is already queued. Do not add a duplicate.
3. `add_task` queues the task. It may start at once.

Write a task that survives unattended:

- `title` states the outcome, not the steps.
- `notes` says how to tell it is finished (a command that must pass, a file that must exist) and what
  must not be touched.
- Do not ask for deletion, pushing, publishing or installs. The loop will block on them.
- `maxLoops` (Loop) is how many times the task runs, default 1. Raise it for work worth repeating.
- `every` needs the user's confirmation in the app. Tell the user.

## Check progress

`list_tasks` for status, `get_task_log` for what the Xuanwu agent decided.

A `blocked` task waits for the user and holds that repo's queue. Report `blockedReason` to the user.
Never work around it: do not edit `.xuanwu/task.json` or `~/.xuanwu/approval.md`, and do not redo
the blocked action yourself.

## Install

Build the server once, from the xuanwu repo: `pnpm install && pnpm --filter @xuanwu/mcp build`.

- Claude Code: `claude mcp add xuanwu -- node <repo>/packages/mcp/dist/index.js`
- Cursor, in `~/.cursor/mcp.json`:
  `{"mcpServers":{"xuanwu":{"command":"node","args":["<repo>/packages/mcp/dist/index.js"]}}}`
- Codex: `codex mcp add xuanwu -- node <repo>/packages/mcp/dist/index.js`

Copy this folder to the agent's skills directory, such as `~/.claude/skills/xuanwu/`.
