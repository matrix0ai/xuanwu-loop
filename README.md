# Xuanwu 玄武

A desktop loop manager for coding CLIs. You queue tasks per project. Xuanwu types each task into
Claude Code, Codex or Cursor's agent, watches the terminal, and asks a second, headless CLI (the
Xuanwu agent) what to do next: wait, reply, pick a menu option, finish, or stop and ask you.

Status: early. Built and tested on macOS only.

## How the loop works

1. A task in `.xuanwu/task.json` starts when the project's CLI is idle.
2. The CLI runs in a tmux session. libghostty-vt keeps the screen state.
3. When the screen is quiet, the Xuanwu agent reads it and decides.
4. It sends only low-risk input. Anything else blocks the task and shows a notification.
5. `maxLoops` is how many times a task runs (default 1). `every` spaces the runs; without
   `maxLoops` a scheduled task repeats until you cancel it.

What the agent may approve comes from `~/.xuanwu/approval.md`. The default allows reading, editing
inside the workspace, running tests and committing finished work locally, and asks for everything
else, including pushing.

## Requirements

- macOS (Linux also needs Zig 0.17 to build; it is untested).
- [pnpm](https://pnpm.io) 9, a Rust toolchain, and `tmux`.
- At least one of `claude`, `codex` or `agent`, signed in. Only `claude` has been tested as the
  Xuanwu agent.

## Run

```bash
pnpm install
pnpm dev      # development
pnpm build    # bundle
```

Add a folder in the project list, pick a CLI, and write a task.

## Optional local model

A small local model rewrites tasks before they are typed and shortens long terminal history.
The loop works without it. Xuanwu looks for an OpenAI-compatible server on port 8989, then Ollama.
On Apple silicon:

```bash
uv tool run --from mlx-lm mlx_lm.server --model mlx-community/Qwen3.5-2B-4bit --port 8989 \
  --chat-template-args '{"enable_thinking":false}'
```

## Use it from another agent

`@xuanwu/mcp` lets an agent list projects, add, list and cancel tasks, and read the decision log.
It cannot approve or unblock a task. See [skills/xuanwu/SKILL.md](skills/xuanwu/SKILL.md) for
setup.

## Known limits

- The decision log is kept in memory and is lost when the app restarts.
- The window does not show when the Xuanwu agent is thinking.
- Clicking a notification does not open the project.

## Development

See [AGENTS.md](AGENTS.md). Specs are in [.spec/ROADMAP.md](.spec/ROADMAP.md).
