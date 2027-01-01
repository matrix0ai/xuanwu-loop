import {
  AI_CLI_SPAWN_ORDER,
  CLAUDE_CLI_COMMAND,
  CODEX_CLI_COMMAND,
  CURSOR_CLI_COMMAND,
} from "./cliCommands";

/** 依次尝试 Cursor → Claude → Codex，再退回系统 shell（与 RFC 0002 产品顺序一致） */
export const PREFERRED_CLI_AUTO = "auto";

export const PREFERRED_CLI_CURSOR = "cursor";
export const PREFERRED_CLI_CLAUDE = "claude";
export const PREFERRED_CLI_CODEX = "codex";

/** 仅启动默认 shell（不先起 agent CLI） */
export const PREFERRED_CLI_SHELL = "shell";

export type PreferredCliValue =
  | typeof PREFERRED_CLI_AUTO
  | typeof PREFERRED_CLI_CURSOR
  | typeof PREFERRED_CLI_CLAUDE
  | typeof PREFERRED_CLI_CODEX
  | typeof PREFERRED_CLI_SHELL;

/** UI 与 `settings.toml` 共用选项列表（顺序即展示顺序） */
export const PREFERRED_CLI_OPTIONS: ReadonlyArray<{
  value: PreferredCliValue;
  label: string;
  description: string;
}> = [
  {
    value: PREFERRED_CLI_AUTO,
    label: "Auto (recommended)",
    description: "Cursor, Claude, then Codex; a shell if none",
  },
  {
    value: PREFERRED_CLI_CLAUDE,
    label: "Claude",
    description: "claude (Claude Code); a shell if missing",
  },
  {
    value: PREFERRED_CLI_CURSOR,
    label: "Cursor CLI",
    description: "cursor; a shell if missing",
  },
  {
    value: PREFERRED_CLI_CODEX,
    label: "Codex",
    description: "codex; a shell if missing",
  },
  {
    value: PREFERRED_CLI_SHELL,
    label: "Shell only",
    description: "No agent CLI, just zsh or PowerShell",
  },
];

/**
 * 将用户选择的 `preferred_cli` 展开为 spawn_session 尝试序列；
 * `null` 表示使用默认 shell（即 invoke 时 command: null）。
 */
export function buildCliSpawnAttempts(preferredRaw: string): readonly (string | null)[] {
  const p = preferredRaw.trim().toLowerCase();
  switch (p) {
    case PREFERRED_CLI_AUTO:
      return [...AI_CLI_SPAWN_ORDER, null];
    case PREFERRED_CLI_CURSOR:
      return [CURSOR_CLI_COMMAND, null];
    case PREFERRED_CLI_CLAUDE:
      return [CLAUDE_CLI_COMMAND, null];
    case PREFERRED_CLI_CODEX:
      return [CODEX_CLI_COMMAND, null];
    case PREFERRED_CLI_SHELL:
      return [null];
    default:
      return [...AI_CLI_SPAWN_ORDER, null];
  }
}
