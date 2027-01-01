import { describe, expect, it } from "vitest";
import {
  formatLlmStatusLine,
  LLM_BACKEND_OLLAMA,
  LLM_BACKEND_OMLX,
  type LlmHealthEntry,
} from "./aiDriverHealth";

describe("formatLlmStatusLine", () => {
  it("空列表返回占位文案", () => {
    expect(formatLlmStatusLine([])).toBe("not checked");
  });

  it("格式化两类后端状态", () => {
    const entries: LlmHealthEntry[] = [
      { provider: LLM_BACKEND_OMLX, reachable: true, detail: "ok" },
      { provider: LLM_BACKEND_OLLAMA, reachable: false, detail: "down" },
    ];
    expect(formatLlmStatusLine(entries)).toBe("oMLX: online · Ollama: offline");
  });
});
