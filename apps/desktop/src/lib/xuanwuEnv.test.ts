import { describe, expect, it } from "vitest";
import { XUANWU_PREFERRED_CLI_ENV } from "./xuanwuEnv";

describe("xuanwuEnv", () => {
  it("uses the same key as Rust PREFERRED_CLI_ENV_KEY", () => {
    expect(XUANWU_PREFERRED_CLI_ENV).toBe("XUANWU_PREFERRED_CLI");
  });
});
