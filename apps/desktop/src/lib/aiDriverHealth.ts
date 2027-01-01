/**
 * 与后端 `ai_driver::LlmHealthEntry` 及 `ai_driver_llm_health` 命令对齐。
 */

export const LLM_BACKEND_OMLX = "omlx";
export const LLM_BACKEND_OLLAMA = "ollama";

export interface LlmHealthEntry {
  provider: string;
  reachable: boolean;
  detail: string;
}

/** 将探测结果格式化为简短状态行（用于底部状态栏）。 */
export function formatLlmStatusLine(entries: readonly LlmHealthEntry[]): string {
  if (entries.length === 0) {
    return "not checked";
  }
  return entries
    .map((e) => {
      const label =
        e.provider === LLM_BACKEND_OMLX
          ? "oMLX"
          : e.provider === LLM_BACKEND_OLLAMA
            ? "Ollama"
            : e.provider;
      return `${label}: ${e.reachable ? "online" : "offline"}`;
    })
    .join(" · ");
}
