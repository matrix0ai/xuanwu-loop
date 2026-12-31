import { describe, expect, it } from "vitest";
import {
  emptyGlobalLlmForm,
  globalLlmFormFromSettings,
  globalLlmFormToSavePayload,
} from "./globalLlmForm";

describe("globalLlmForm", () => {
  it("从 GlobalSettings 映射为表单字符串", () => {
    const f = globalLlmFormFromSettings({
      omlxUrl: "http://127.0.0.1:8989",
      omlxApiKey: null,
      omlxModel: "m1",
      ollamaUrl: undefined,
      ollamaApiKey: "k",
      ollamaModel: "",
    });
    expect(f.omlxUrl).toBe("http://127.0.0.1:8989");
    expect(f.omlxApiKey).toBe("");
    expect(f.omlxModel).toBe("m1");
    expect(f.ollamaUrl).toBe("");
    expect(f.ollamaApiKey).toBe("k");
    expect(f.ollamaModel).toBe("");
  });

  it("toSavePayload 透传六项", () => {
    const base = emptyGlobalLlmForm();
    const payload = globalLlmFormToSavePayload({ ...base, omlxUrl: "http://x" });
    expect(payload).toEqual({
      omlxUrl: "http://x",
      omlxApiKey: "",
      omlxModel: "",
      ollamaUrl: "",
      ollamaApiKey: "",
      ollamaModel: "",
    });
  });
});
