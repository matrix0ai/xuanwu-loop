import { describe, expect, it } from "vitest";
import { CMD_GET_GLOBAL_SETTINGS_RAW, CMD_SAVE_GLOBAL_SETTINGS_RAW } from "./globalSettingsIpc";

describe("globalSettingsIpc", () => {
  it("invoke 名称与后端 command 一致", () => {
    expect(CMD_GET_GLOBAL_SETTINGS_RAW).toBe("get_global_settings_raw");
    expect(CMD_SAVE_GLOBAL_SETTINGS_RAW).toBe("save_global_settings_raw");
  });
});
