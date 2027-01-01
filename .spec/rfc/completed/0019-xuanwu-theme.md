# RFC 0019: Xuanwu theme: Han lacquer, switchable

**Status:** Implemented

## Summary

A second colour theme, Xuanwu (玄武), modelled on Han lacquerware and the Xuanwu eaves tile. It is the default, and the user can switch back to the current blue-black theme.

## Problem

The app's colours are a generic blue-black dashboard and say nothing about the product.

## Goals

One recognisable Xuanwu identity across the repo list, project window, terminal, Monaco views and settings dialog. Text contrast of at least 4.5:1.

## Non-goals

A light theme. New layout or controls (RFC 0016 owns layout). A new app icon. Custom user themes.

## Design

玄 is a black with red in it: lacquer black grounds, cinnabar for action, ochre for lines of attention.

| Token | Value | Use |
| :--- | :--- | :--- |
| `--bg-deep` | `#140d0b` | Window and terminal ground |
| `--bg-card` | `#1d1412` | Panels and cards |
| `--bg-header` | `#271a16` | Headers, inputs, buttons |
| `--border-color` | `#3d2a23` | Rules |
| `--text-main` | `#f3e6d0` | Text |
| `--text-muted` | `#ab9484` | Secondary text |
| `--accent-fill` | `#b5321f` | Primary buttons, white text |
| `--accent-primary` | `#e8654a` | Focus, active tab, running |
| `--accent-gold` | `#d8a13a` | Blocked |
| `--accent-success` | `#86b57c` | Done |

The one signature is a round eaves-tile mark, a snake coiled round a tortoise scute, drawn as inline SVG. It appears in the repo list header and the project pane header, and the snake ring marks a running project. No other ornament.

Hard-coded colours in the stylesheets move to tokens. Terminal and Monaco palettes come from the same theme. The theme is chosen in the global settings dialog and stored in `settings.toml` as `theme = "xuanwu" | "midnight"`, default `xuanwu`. Open windows apply a change without restart.

### Task 1

`App.css`, `globalSettingsDialog.css`: tokens for both themes under `:root[data-theme]`; no colour literals outside the token blocks.

### Task 2

`theme` setting in Rust settings and the dialog; apply to document, xterm and Monaco. Test the default and an unknown value.

### Task 3

The eaves-tile mark component.

## Acceptance

A new install shows the Xuanwu theme. Switching to Midnight restores today's colours in every window, terminal included. All text pairs meet 4.5:1.
