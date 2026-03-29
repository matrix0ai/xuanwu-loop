import { describe, expect, it, vi } from "vitest";
import { spawnAiCliSessionWithFallback } from "./aiCliSpawnOrder";
import {
  AI_CLI_SPAWN_ORDER,
  CLAUDE_CLI_COMMAND,
  CODEX_CLI_COMMAND,
  CURSOR_CLI_COMMAND,
} from "./cliCommands";
import {
  PREFERRED_CLI_AUTO,
  PREFERRED_CLI_CLAUDE,
  PREFERRED_CLI_CODEX,
  PREFERRED_CLI_CURSOR,
  PREFERRED_CLI_SHELL,
  buildCliSpawnAttempts,
} from "./preferredCli";

describe("AI_CLI_SPAWN_ORDER", () => {
  it("lists Cursor CLI first, then Claude, then Codex", () => {
    expect(AI_CLI_SPAWN_ORDER).toEqual([
      CURSOR_CLI_COMMAND,
      CLAUDE_CLI_COMMAND,
      CODEX_CLI_COMMAND,
    ]);
  });
});

describe("buildCliSpawnAttempts", () => {
  it("auto mode tries all CLIs then shell", () => {
    expect(buildCliSpawnAttempts(PREFERRED_CLI_AUTO)).toEqual([
      CURSOR_CLI_COMMAND,
      CLAUDE_CLI_COMMAND,
      CODEX_CLI_COMMAND,
      null,
    ]);
  });

  it("single-CLI modes append shell fallback", () => {
    expect(buildCliSpawnAttempts(PREFERRED_CLI_CURSOR)).toEqual([CURSOR_CLI_COMMAND, null]);
    expect(buildCliSpawnAttempts(PREFERRED_CLI_CLAUDE)).toEqual([CLAUDE_CLI_COMMAND, null]);
    expect(buildCliSpawnAttempts(PREFERRED_CLI_CODEX)).toEqual([CODEX_CLI_COMMAND, null]);
  });

  it("shell-only uses one null step", () => {
    expect(buildCliSpawnAttempts(PREFERRED_CLI_SHELL)).toEqual([null]);
  });

  it("unknown value falls back to auto-like chain", () => {
    expect(buildCliSpawnAttempts("typo")).toEqual([
      CURSOR_CLI_COMMAND,
      CLAUDE_CLI_COMMAND,
      CODEX_CLI_COMMAND,
      null,
    ]);
  });
});

describe("spawnAiCliSessionWithFallback", () => {
  it("stops on first successful spawn_session (auto → cursor)", async () => {
    const invoke = vi.fn().mockResolvedValue(undefined);
    await spawnAiCliSessionWithFallback("/tmp/ws", PREFERRED_CLI_AUTO, invoke);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenNthCalledWith(1, "spawn_session", {
      command: CURSOR_CLI_COMMAND,
      cwd: "/tmp/ws",
    });
  });

  it("claude-only succeeds on first spawn when claude is available", async () => {
    const invoke = vi.fn().mockResolvedValue(undefined);
    await spawnAiCliSessionWithFallback("/proj", PREFERRED_CLI_CLAUDE, invoke);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenNthCalledWith(1, "spawn_session", {
      command: CLAUDE_CLI_COMMAND,
      cwd: "/proj",
    });
  });

  it("claude-only falls back to shell when claude binary is missing", async () => {
    const invoke = vi
      .fn()
      .mockRejectedValueOnce(new Error("no claude"))
      .mockResolvedValueOnce(undefined);

    await spawnAiCliSessionWithFallback("/proj", PREFERRED_CLI_CLAUDE, invoke);

    expect(invoke).toHaveBeenCalledTimes(2);
    expect(invoke).toHaveBeenNthCalledWith(1, "spawn_session", {
      command: CLAUDE_CLI_COMMAND,
      cwd: "/proj",
    });
    expect(invoke).toHaveBeenNthCalledWith(2, "spawn_session", {
      command: null,
      cwd: "/proj",
    });
  });

  it("falls through order then uses default shell for auto", async () => {
    const invoke = vi
      .fn()
      .mockRejectedValueOnce(new Error("no cursor"))
      .mockRejectedValueOnce(new Error("no claude"))
      .mockRejectedValueOnce(new Error("no codex"))
      .mockResolvedValueOnce(undefined);

    await spawnAiCliSessionWithFallback("/proj", PREFERRED_CLI_AUTO, invoke);

    expect(invoke).toHaveBeenCalledTimes(4);
    expect(invoke).toHaveBeenNthCalledWith(1, "spawn_session", {
      command: CURSOR_CLI_COMMAND,
      cwd: "/proj",
    });
    expect(invoke).toHaveBeenNthCalledWith(2, "spawn_session", {
      command: CLAUDE_CLI_COMMAND,
      cwd: "/proj",
    });
    expect(invoke).toHaveBeenNthCalledWith(3, "spawn_session", {
      command: CODEX_CLI_COMMAND,
      cwd: "/proj",
    });
    expect(invoke).toHaveBeenNthCalledWith(4, "spawn_session", {
      command: null,
      cwd: "/proj",
    });
  });

  it("shell-only calls spawn once with null command", async () => {
    const invoke = vi.fn().mockResolvedValue(undefined);
    await spawnAiCliSessionWithFallback("/ws", PREFERRED_CLI_SHELL, invoke);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith("spawn_session", { command: null, cwd: "/ws" });
  });
});
