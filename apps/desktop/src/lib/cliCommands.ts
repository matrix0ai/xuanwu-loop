/** Cursor shell CLI binary (must be on `PATH`). */
export const CURSOR_CLI_COMMAND = "cursor";

/** Anthropic Claude Code CLI. */
export const CLAUDE_CLI_COMMAND = "claude";

/** OpenAI Codex / codex CLI when installed globally. */
export const CODEX_CLI_COMMAND = "codex";

/**
 * 当 `preferred_cli = auto` 时的尝试顺序。
 */
export const AI_CLI_SPAWN_ORDER = [
  CURSOR_CLI_COMMAND,
  CLAUDE_CLI_COMMAND,
  CODEX_CLI_COMMAND,
] as const;
