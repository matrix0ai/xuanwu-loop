# RFC 0017: Multiple project windows and repo list

**Status:** Implemented

## Summary

One app: a standalone repo list window, and one project window per repo folder, scoped to that folder.

## Problem

The app has one window. The task runner picks the `main` terminal or else any terminal, so with several projects a task could be typed into the wrong one. The window capability covers only `main`.

## Goals

Work on several projects at once and see at a glance which are running.

## Non-goals

Two windows for one project. Keeping loops running after their window closes.

## Design

Each project window is scoped to one canonical repo folder, and its label is derived from that path. Its file tree, git status, terminal, tasks and log show only that folder. Opening an already open project focuses its window. The capability file covers the repo list window and project window labels.

Every terminal, task and log operation is routed by the project's window label. The fallback to `main` or any session is removed. Events (`pt_output`, `ai_driver_msg`, `workspace_tasks_updated`) go to the owning window only.

Repo list: known projects are stored in `~/.xuanwu/repos.json`. The list lives in its own standalone window, not inside project windows. That window opens at app start, can add a folder, can remove a project (its window closes and no file is touched), and can be reopened from the app menu. Closing it leaves project windows and their loops running. Each entry shows one state:

| State | Meaning |
| :--- | :--- |
| running | window open, a task is `running` |
| blocked | window open, a task is waiting for the user |
| idle | window open, no running or blocked task |
| closed | no window |

The repo list window is small (420×560, at least 340×320). Each entry is one row with a state dot, name, path and state label. "Add folder" is the primary button.

Clicking an entry brings its window to the front, or opens one. Closing a window stops its loop; the tmux session survives (RFC 0015) and reattaches on reopen.

Blocked notification: when a task becomes `blocked`, xuanwu shows a system notification with the project name, task title and reason, using `tauri-plugin-notification`. It fires once per block, also when the window is in front or the repo list is closed. Clicking it should open or focus the project window; desktop click handling in the plugin is unverified, so check it first and use a native notification API if it is missing. The blocked state stays visible in the repo list and task list, so a missed or denied notification loses nothing.

### Task 1

`lib.rs`, `task_runner.rs`, capability file: repo list window, open-or-focus command, per-window routing. Test that a task is never sent to another project's session.

### Task 2

Repo registry, state events to the repo list window, repo list view, blocked notification and its permission request.

## Acceptance

The app starts on the repo list window, and project windows contain no repo list. With two projects open, each task reaches its own terminal. Opening an open project focuses it. The list shows running, blocked, idle and closed correctly, and a click opens or focuses. A task that becomes blocked produces exactly one notification.
