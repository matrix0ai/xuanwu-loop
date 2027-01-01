# RFC 0014: Xuanwu agent: decisions via CLI runtime (child of 0012)

**Status:** Implemented

**Parent:** [0012](0012-loop-manager.md)

## Summary

Watching the screen and deciding is the key capability of xuanwu. The Xuanwu agent watches the CLI running a task, keeps its own memory, and decides what to do next. A headless coding CLI decides, from the real terminal text with repeats removed.

## Problem

Nothing watches the running CLI. Regex matching cannot tell working from stuck, asking or finished.

## Goals

The Xuanwu agent decides by judgement when to wait, answer, verify, finish or ask the user.

## Non-goals

Task file and scheduling (RFC 0013). Session handling and screen capture (RFC 0015). Pattern rules that judge the screen.

## Design

Watch: the agent is consulted when the screen goes quiet, and again at the time it asked for (`nextCheckSeconds`), even if the screen never goes quiet. Spinners and hangs are its to judge.

Cheap check first: after a `wait`, the agent is not asked again while the screen's words are the same (spinner glyphs and counters aside), for up to 10 minutes.

History: the captured scrollback (3000 lines) is deduplicated, keeping the latest occurrence of each repeated line, and cut to its newest 60,000 characters. No model rewrites it. The last 40 lines of the visible screen are passed verbatim.

Decide: a one-shot headless process of the effective CLI (`claude -p`, `agent -p`, `codex exec`), read-only, deciding from the CLI's output alone. `claude` gets only Read, Grep and Glob, `codex` its read-only sandbox, `agent` its ask mode. Input: the approval policy, the task, which run of how many, inputs sent this run, elapsed time, what the user typed since the last check, its memory, the history and the verbatim tail. Output:

```json
{ "action": "wait | send | done | blocked", "input": "", "keys": [], "risk": "low | high | unknown",
  "reason": "", "memory": "", "nextCheckSeconds": 60 }
```

Memory: each call is a fresh process, so the agent writes in `memory` whatever it needs next time. Xuanwu stores it per task and returns it unchanged. The agent decides what is worth remembering.

Selecting options: CLIs often stop on a menu (numbered list, arrow-key selection, checkboxes, yes/no). The agent reads the options and the highlighted one, then answers with `input` (text such as `2`) or `keys` (`Up`, `Down`, `Space`, `Enter`, `Esc`, `Tab`), sent through `tmux send-keys`. It chooses as the user would, guided by the approval policy and the task. This covers design and approach choices, not only permissions. The `risk` gate applies to the chosen option, and one selection counts as one input. The log records the options offered and the one picked, so the user can review it.

Deciding for the user: questions and open decisions the CLI raises (design, wording, scope, how to test, which fix) are the agent's to answer as the user would, with the choices named in `reason`. Its memory holds facts and cannot override this.

Finishing: `done` means the whole task, not the last step the agent asked for. While allowed work remains, the agent sends the next instruction. What the policy or task notes forbid, offers and optional follow-ups are not remaining work: the agent answers `done` and lists them in `reason`. It blocks only when the task itself cannot be finished without a forbidden action or a fact only the user has, or the CLI is stuck.

Committing: when the work is finished and verified but uncommitted, the agent tells the CLI to commit locally, never push, unless the policy or the task notes forbid it.

Verifying: there is no verify field. Before `done`, the agent decides what evidence it needs, asks the CLI to run that check with `send`, and judges the result on screen.

Manual input: when the user types, the agent sees it and decides whether to keep waiting or carry on.

| Action | Effect |
| :--- | :--- |
| `wait` | Check again on screen change or after `nextCheckSeconds`. |
| `send` | Send `input` to the session and count it. |
| `done` | Mark the task done and dispatch the next. |
| `blocked` | Mark the task blocked, show `reason`, pause this project's queue. |

One fixed limit: `send` goes through only when `risk` is `low`. There is no cap on inputs within a run; the agent sees how many it sent and judges when to stop. `maxLoops` counts runs (RFC 0013). If the agent itself cannot answer (three failed calls: timeout or bad JSON), the task blocks, since nothing is left to judge.

Resume: the user handles a blocked task in the app with Continue or Cancel. Continue goes on with the same run and keeps the memory.

Approval policy: `~/.xuanwu/approval.md`, written by the user in plain language. It is read once when the task starts, so the running CLI cannot loosen it mid-task. With no file, the default is: allow reading, editing inside the workspace, running tests and committing finished work to the local repository; choices of approach and wording are the agent's; ask for everything else, including deletion, git push, publishing, network writes, credentials and installs.

While a loop task runs, the RFC 0005 regex auto-confirm is off. The first input is the task as the user wrote it: title, notes and references. Each decision is logged on `ai_driver_msg`. While a decision is in progress the window shows "Deciding…" in the status bar and on the running task.

Security: the screen is untrusted text and may try to steer either model. The risk judgement is a model's opinion, not a sandbox. Allowing tests allows running code the CLI just changed. Screen content leaves the machine when the CLI uses a hosted model.

### Task 1

New `decider.rs`: condense, prompt, headless spawn per CLI, timeout, JSON parse, risk gate, memory round trip. Verify each CLI's flags against its current help. Add the prompt patterns to RFC 0010.

### Task 2

`task_runner.rs`: watch loop, apply actions, policy snapshot, regex auto-confirm off during a loop task. Test with a fake decider.

## Acceptance

With a fake decider: a screen that never goes quiet is still checked at `nextCheckSeconds`; `memory` from one call arrives in the next; `send` with `keys` `["Down","Enter"]` selects the second item of a test menu; `send` with `risk: high` writes nothing and blocks.
