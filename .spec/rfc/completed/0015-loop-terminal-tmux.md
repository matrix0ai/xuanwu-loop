# RFC 0015: tmux sessions and libghostty-vt screen state (child of 0012)

**Status:** Implemented

**Parent:** [0012](0012-loop-manager.md)

## Summary

tmux owns each agent CLI session. The app renders with xterm.js, and libghostty-vt in Rust keeps the screen state the Xuanwu agent reads.

## Problem

The CLI dies with the app, and the Rust side has no rendered screen to hand to the Xuanwu agent.

## Goals

One session per workspace and agent CLI, shared by its tasks, that survives app restarts, and can be read and written by the runner.

## Non-goals

The Ghostty application or its renderer. Multiple panes. Running the loop while the app is closed.

## Design

Session: `tmux -L xuanwu new-session -A -s <workspace-hash>-<cli>`, started with the chosen CLI, with `status off` so no status bar or clock appears on the screen. Tasks of a project share the session, so later tasks see earlier context. When a window reopens on a running task, the Xuanwu agent reads the screen and decides how to go on. The app's PTY runs the attach client, so `p_input` and `pt_resize` are unchanged.

Screen read: the bytes of the attach client go to xterm.js and also into a headless libghostty-vt terminal of the same size. Its visible grid is the current screen. Older lines come from `tmux capture-pane -p -J -S -200`, because the attach client draws on the alternate screen and carries no history. Input: `load-buffer` plus `paste-buffer -p` for text, `send-keys` for Enter and single keys. The runner no longer writes to the PTY directly.

Rendering: unchanged, xterm.js shows the attach client.

Terminal behaviour matches a regular terminal:

| Input or output | Behaviour |
| :--- | :--- |
| Shift+Enter | Sends `ESC CR`, which agent CLIs read as a new line, not submit |
| Wheel | Scrolls tmux history (`mouse on`) |
| Drag select | Copies to the system clipboard on release (`copy-command pbcopy` on macOS) |
| Option+drag, then Cmd+C | Selects and copies in xterm.js |
| UTF-8 | The client runs with `tmux -u`; a character split across two PTY reads is kept whole |

Dependency: a Rust binding for libghostty-vt, built with Zig. Bindings pin different Zig versions (0.15 to 0.17), and the library API is still changing, so pin the binding and Zig versions, and add Zig to CI. The binding sits behind `screen.rs` so it can be replaced.

A user can also attach from any native terminal: `tmux -L xuanwu attach`.

A missing `tmux` stops loop tasks with an install message.

Tauri-free code lives in crates named by function in the Cargo workspace at the repo root: `crates/tmux-session` and `crates/term-screen`.

### Task 1

`lib.rs`, new `tmux.rs`: create or attach, capture, send. Integration test against a private socket.

### Task 2

New `screen.rs`: feed attach output into libghostty-vt, follow resize, expose visible text. Unit test with a redraw sequence.

## Acceptance

Quit and reopen the app: the CLI session is still there. Typing, resize, scrollback, selection and CJK input still work. The visible text from `screen.rs` matches `capture-pane` after a full-screen CLI redraw.
