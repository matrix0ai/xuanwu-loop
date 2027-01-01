export const LLM_PROVIDER_AUTO = "auto";
export const LLM_PROVIDER_OMLX = "omlx";
export const LLM_PROVIDER_OLLAMA = "ollama";

export type LlmProviderValue =
  | typeof LLM_PROVIDER_AUTO
  | typeof LLM_PROVIDER_OMLX
  | typeof LLM_PROVIDER_OLLAMA;

export const LLM_PROVIDER_OPTIONS: ReadonlyArray<{
  value: LlmProviderValue;
  label: string;
  description: string;
}> = [
  {
    value: LLM_PROVIDER_AUTO,
    label: "Auto (recommended)",
    description: "oMLX first, then Ollama",
  },
  {
    value: LLM_PROVIDER_OMLX,
    label: "oMLX",
    description: "Prefer oMLX",
  },
  {
    value: LLM_PROVIDER_OLLAMA,
    label: "Ollama",
    description: "Prefer Ollama",
  },
];

/**
 * 将 LLM 选择展开为尝试序列。
 */
export function buildLlmProviderAttempts(preferredRaw: string): readonly string[] {
  const p = preferredRaw.trim().toLowerCase();
  switch (p) {
    case LLM_PROVIDER_AUTO:
      return [LLM_PROVIDER_OMLX, LLM_PROVIDER_OLLAMA];
    case LLM_PROVIDER_OMLX:
      return [LLM_PROVIDER_OMLX, LLM_PROVIDER_OLLAMA];
    case LLM_PROVIDER_OLLAMA:
      return [LLM_PROVIDER_OLLAMA, LLM_PROVIDER_OMLX];
    default:
      return [LLM_PROVIDER_OMLX, LLM_PROVIDER_OLLAMA];
  }
}
