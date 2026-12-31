# RFC 0016: Project window layout

**Status:** Approved

## Summary

Each project window has a left pane (file tree, git status) and a main area with tabs: the terminal, files and git diffs.

## Problem

The main area shows only the terminal and the decision log. Files and diffs cannot be viewed.

## Goals

Read files and diffs without losing sight of, or restarting, the running CLI.

## Non-goals

Editing files. Staging or committing. Window management (RFC 0017).

## Design

Left pane: file tree above git status, as today.

Main area tabs: the terminal tab is first, always present and cannot be closed. Clicking a file opens a file tab. Clicking a changed file in git status opens a diff tab. File and diff tabs can be closed. Opening the same path again focuses its tab.

The terminal stays mounted while another tab is shown, so its state and size are kept.

The task list stays in the right panel and the decision log stays under the main area.

File and diff views use Monaco, already a dependency, read-only. Paths are resolved inside the project root only.

### Task 1

`App.tsx`, new `MainTabs.tsx`: tab model and terminal persistence. Unit test for open, focus and close.

### Task 2

New Rust commands to read a file and a file's HEAD version, rejecting paths outside the root. `FileView.tsx`, `DiffView.tsx`. Test the path check.

## Acceptance

With a CLI running, open a file and a diff, switch back: the terminal is unchanged. The terminal tab has no close control. A path outside the project is refused.
