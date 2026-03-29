import type { InvokeArgs } from "@tauri-apps/api/core";
import { buildCliSpawnAttempts } from "./preferredCli";

export {
  AI_CLI_SPAWN_ORDER,
  CLAUDE_CLI_COMMAND,
  CODEX_CLI_COMMAND,
  CURSOR_CLI_COMMAND,
} from "./cliCommands";

export type SpawnSessionInvoker = (
  commandName: string,
  args?: InvokeArgs
) => Promise<unknown>;

/**
 * 按工作区设置展开 CLI 尝试序列并依次 spawn；`preferredCli` 与 `.xuanwu/settings.toml` 中字段一致。
 */
export async function spawnAiCliSessionWithFallback(
  cwd: string,
  preferredCli: string,
  invoke: SpawnSessionInvoker,
  onAttemptFailed?: (command: string | null, error: unknown) => void
): Promise<void> {
  const attempts = buildCliSpawnAttempts(preferredCli);
  for (const command of attempts) {
    try {
      await invoke("spawn_session", { command, cwd });
      return;
    } catch (error) {
      onAttemptFailed?.(command, error);
    }
  }
}
