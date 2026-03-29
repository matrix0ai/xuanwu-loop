description: Managing the Tauri monorepo for xuanwu (玄武), covering workspace configuration and development workflows.
---

# Tauri Project Management Skill 🚀

This skill manages the Tauri monorepo for "xuanwu (玄武)", ensuring consistent development patterns across the desktop app and shared packages.

## 🏗 Monorepo Structure

- **`apps/desktop/`**: The main Tauri + React + Vite application.
  - Controls the 3-column UI layout.
  - Integrates xterm.js and PTY logic in Rust.
- **`packages/ui/`**: Shared React components.
  - Exported as `@xuanwu/ui`.
- **`packages/config-*/`**: Shared linting and TS configurations.

## 🛠 Common Workflows

### 🏎 Running Development Servers
- Start overall development (apps + packages): `pnpm dev`
- Run only the Tauri app: `pnpm --filter desktop dev`

### 📦 Managing Dependencies
- Add a dependency to the desktop app: `pnpm add [pkg] --filter desktop`
- Link a shared package to the app: `pnpm add @xuanwu/ui --filter desktop`

### 🖥 Tauri Specifics
- Sync Tauri core configuration: Edit `apps/desktop/src-tauri/tauri.conf.json`.
- Rust logic (PTY integration): Located in `apps/desktop/src-tauri/src/main.rs`.

---

## 🎨 UI & Layout Principles

1.  **3-Column Layout**: 
    - Left: `@xuanwu/ui/Sidebar` (File Tree + Git status)
    - Middle: `@xuanwu/ui/TerminalArea` (xterm.js + AI Logs)
    - Right: `@xuanwu/ui/TaskPanel` (Task List + Input)
2.  **Shared Styling**: Use CSS variables in `packages/ui` for consistent theaming across the app.
