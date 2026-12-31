import { describe, expect, it } from "vitest";
import {
  GLOBAL_LLM_FIELD_OMLX_API_KEY,
  GLOBAL_LLM_FIELD_OMLX_MODEL,
  GLOBAL_LLM_FIELD_OMLX_URL,
} from "./globalLlmFieldIds";

describe("globalLlmFieldIds", () => {
  it("id 保持稳定且唯一前缀", () => {
    expect(GLOBAL_LLM_FIELD_OMLX_URL.startsWith("global-llm-")).toBe(true);
    expect(new Set([GLOBAL_LLM_FIELD_OMLX_URL, GLOBAL_LLM_FIELD_OMLX_MODEL, GLOBAL_LLM_FIELD_OMLX_API_KEY]).size).toBe(3);
  });
});
