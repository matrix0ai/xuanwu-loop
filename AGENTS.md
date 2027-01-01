# AGENTS.md — Xuanwu Monorepo AI Agent Guidelines

Instructions for AI agents (Cursor, Copilot, Claude, etc.) working in **xuanwu-auto (玄武)**.

**Location:** repository root (`/AGENTS.md`). Cursor and similar tools often ingest this file as default project guidance—keep it factual when workflows change.

---

## Package manager

**pnpm only.** Root `package.json` sets `"packageManager": "pnpm@9.0.0"` and `"preinstall": "npx only-allow pnpm"` so mistaken `npm install` / `yarn` fails fast.

| Do | Don’t |
|----|--------|
| `pnpm install` (repo **root**) | `npm install`, `npm ci`, `yarn` |
| `pnpm add <pkg> --filter desktop` | `npm install` under `apps/desktop` |
| `pnpm run <script> --filter desktop` | `npm run` in workspace packages |
| `pnpm dev`, `pnpm build` (root scripts) | Mixing lockfiles |

**Lockfile:** `pnpm-lock.yaml` is canonical. **`package-lock.json` is gitignored** — if it appears locally, delete it and run `pnpm install` at root.

---

## Monorepo layout

```
xuanwu-auto/
├── apps/desktop/          # Tauri v2 + React + Vite (main UI)
├── crates/                # Tauri-free Rust crates named by function: repo-id, term-screen, tmux-session (workspace root: ./Cargo.toml)
├── packages/              # Shared packages (when present)
├── skills/                # Skills shipped to other agents (xuanwu)
├── docs/                  # Project page (GitHub Pages)
├── .spec/                 # RFCs (.spec/rfc/); index: .spec/ROADMAP.md
├── Cargo.toml             # Rust workspace root
├── pnpm-workspace.yaml
├── turbo.json             # turbo run lint/build (root dev uses filter, not turbo dev)
└── AGENTS.md
```

### Root scripts

| Script | Meaning |
|--------|---------|
| `pnpm dev` | `pnpm --filter desktop tauri dev` (Vite + Rust dev) |
| `pnpm build` | `pnpm --filter desktop tauri build` |
| `pnpm lint` | `turbo run lint` |
| `pnpm format` | Prettier on `*.{ts,tsx,md}` |

### Desktop-only commands

```bash
pnpm --filter desktop test      # Vitest (apps/desktop)
pnpm --filter desktop exec tsc --noEmit
```

Rust checks:

```bash
cargo check --workspace
cargo test --workspace
```

---

## Rust / Tauri

- Library entry: `apps/desktop/src-tauri/src/lib.rs` (not legacy `main.rs`-only layout).
- Use **Tauri v2** APIs.
- **IPC:** Frontend `invoke` uses camelCase keys; Rust `#[tauri::command]` parameters must use **snake_case** (not camelCase identifiers). Payload structs need `#[serde(rename_all = "camelCase")]` when matching the frontend. Before finishing TS/RS edits in `apps/desktop`, apply the agent skill **`.cursor/skills/tauri-ipc-review/SKILL.md`**.
- After Rust changes, run `cargo check` (and targeted `cargo test`) under `src-tauri/` before assuming CI green.
- `tauri.conf.json` uses **`pnpm dev`** / **`pnpm build`** for `beforeDevCommand` / `beforeBuildCommand` (run from `apps/desktop` context).

---

## Frontend (`apps/desktop`)

- **React 19**, **TypeScript**, **Vite 7**.
- **Styling:** global theme in `App.css` (CSS variables: `--bg-deep`, `--accent-primary`, etc.). No Tailwind in tree unless the project explicitly adds it later.
- **Fonts:** IBM Plex Sans + JetBrains Mono (see `App.css` imports).
- **Icons:** prefer inline SVG; don’t use emoji as UI icons.
- **Global settings UI:** Radix primitives (`@radix-ui/react-dialog`, `tabs`, `label`) + `components/globalSettingsDialog.css`; Monaco for raw `settings.toml` tab (`@monaco-editor/react`, `vite-plugin-monaco-editor`). Import order: see existing `vite.config.ts` (`createRequire` for the Monaco plugin CJS interop).

---

## RFCs & specs

- RFC index: **`.spec/ROADMAP.md`**. Specs are in `.spec/rfc/`; manage them with the `specify` skill.
- **Policy:** `.spec/rfc/completed/0007-rfc-authoring-policy.md` — one RFC per coherent topic; **new behavior or public contract → new numbered RFC or revise the owning RFC**; avoid dumping unrelated sections into a single “mega” RFC.
- Cross-reference relevant RFCs when changing persistence, AI Driver, task queue, LLM backends, or **prompt patterns** (e.g. 0004–0010; **0010** owns named pattern I/O for each LLM call).
- **Agent bridge (RFC 0003 / 0018):** HTTP on **`127.0.0.1`**, started with the app. Port and token are written to **`~/.xuanwu/bridge.json`** (0600); **`XUANWU_MCP_HTTP_PORT`** / **`XUANWU_MCP_HTTP_TOKEN`** fix them. Every data route needs the token. **`@xuanwu/mcp`** (`packages/mcp`) exposes the task and debug tools; usage is in **`skills/xuanwu/SKILL.md`**. No route may approve or unblock a task.
- **Loop (RFC 0013 / 0014):** `watch.rs` watches each project's screen; `crates/loop-decider` asks a headless CLI; `crates/task-file` owns `.xuanwu/task.json`. End-to-end check (calls `claude`): `cargo test -p xuanwu -- --ignored`.
- **AI Driver idle heartbeat (RFC 0005):** optional — set **`XUANWU_AI_DRIVER_IDLE_HEARTBEAT_SECS`** (e.g. `120`) to emit **`OBSERVE_HEARTBEAT`** on `ai_driver_msg` only (no PTY injection). Add **`XUANWU_AI_DRIVER_MONITOR_ON_HEARTBEAT=1`** (or `true`) **together with** the heartbeat interval to run **RFC 0010 `P-MONITOR`** on PTY tail each tick (`P_MONITOR_OK` / `MONITOR_SKIP_EMPTY`; still no PTY injection). **`P-MONITOR`** also receives a **per-session digest** of recent `ai_driver_msg` rows from **`ai_driver_log::recent_digest_for_session`** (see **`MONITOR_DIGEST_MAX_LINES`**). Confirm-regex host extras live in **`host_cli_patterns.rs`** (Claude / `agent`+Cursor / Codex branches). **Auto-approve PTY bytes:** default **`y\n`**; when the **spawned** CLI tag contains **`codex`**, **`a\n`** (Codex approval UI).

---

## Toolchain

`tmux` is required at run time. Building `crates/term-screen` on Linux needs **Zig 0.17**; macOS uses a prebuilt library. The optional local model is described in **`README.md`**.

---

## Testing

- **TS:** `apps/desktop` — Vitest (`src/**/*.test.ts`), run via `pnpm --filter desktop test`.
- **Rust:** `cargo test --workspace` from the repo root.
- For new logic, add or extend tests in the same PR when reasonable.

---

## Global & workspace settings

- **Global:** `~/.xuanwu/settings.toml` (paths, oMLX/Ollama, `last_workspace`, etc.).
- **Per workspace:** `<workspace>/.xuanwu/settings.toml` (`preferred_cli`, `llm_provider`, …).
- **IPC:** use stable invoke names; frontend may define `lib/*Ipc.ts` consts. Raw TOML: `get_global_settings_raw` / `save_global_settings_raw` (validated on save).

---

## Repo-specific skills

- `.claude/skills/tauri_project/SKILL.md` — monorepo + Tauri workflows (**pnpm** called out explicitly).
- `.claude/skills/rfc_management/SKILL.md` — RFC lifecycle and indices.

Use these when editing Tauri/RFC areas instead of inventing divergent process.

---

## Icons (Tauri)

- Source artwork should respect platform guidelines (e.g. macOS: safe inset in 1024×1024, not edge-to-edge).
- Regenerate app icons from a **project-tracked** PNG when available.

  From repo root:

  `pnpm --filter desktop exec tauri icon path/to/source.png`

  Or from `apps/desktop`: `pnpm run tauri icon path/to/source.png`

---

## CI & git hooks

- **GitHub Actions:** **`.github/workflows/ci.yml`** — on push/PR to `main`/`master`, runs on **Ubuntu**: install Linux deps for Tauri-linked crates, `tmux` and Zig → **`pnpm install --frozen-lockfile`** → **`pnpm --filter desktop test`** (Vitest) → **`pnpm --filter desktop lint`** (ESLint) → **`pnpm --filter desktop exec tsc --noEmit`** → **`cargo test --workspace`**.
- **Husky / lint-staged:** **not** wired in root `package.json` today. If the project adds git hooks later, treat failing hooks as **blocking** and fix the underlying issue (do not bypass without explicit maintainer consent).
- **Suggested pre-merge checks (run locally):**

```bash
pnpm install                    # repo root
pnpm lint                       # turbo: ESLint in packages that define `lint` (e.g. desktop)
pnpm --filter desktop test
pnpm --filter desktop exec tsc --noEmit
cargo check --workspace && cargo test --workspace
```

---

## Agent behavior

- **Don’t guess the package manager** — this repo is **pnpm**.
- Prefer **root** `pnpm install` and **`--filter desktop`** for app deps.
- Keep changes scoped to the task; match existing naming, imports, and comment level.
- Don’t add unsolicited root-level docs; update **this file** or **RFCs** when conventions change.

---

## 中文摘要（给维护者速览）

- **包管理：只用 pnpm**（根目录 `packageManager` + `preinstall: only-allow pnpm`）。禁止依赖 `npm`/`yarn` 或提交 `package-lock.json`（已 gitignore）。
- **开发：** 根目录 `pnpm dev` / `pnpm build`；**`pnpm lint`**（Turbo + ESLint）；桌面测试 `pnpm --filter desktop test`；改 Rust 后在 `apps/desktop/src-tauri` 跑 `cargo check` / `cargo test`。
- **技术栈：** Tauri v2 + React 19 + Vite；全局样式变量在 `App.css`；全局设置弹窗用 Radix + Monaco（见上方 Frontend 节）。
- **规范：** **`.spec/ROADMAP.md`** 含 **功能 → RFC** 对照表 + RFC 列表（含 **0009**、**0010** AI Driver prompt patterns）；新功能/契约优先**新 RFC 或修订归属 RFC**，勿堆成单篇大杂烩（`0007`）。
- **CI / Husky：** 已提交 **`.github/workflows/ci.yml`**（见上）；**未**配置 Husky；合并前仍建议本地跑上一节命令。
