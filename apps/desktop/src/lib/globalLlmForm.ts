import type { GlobalSettings } from "./globalSettings";

/** 全局 LLM（oMLX / Ollama）表单状态：空字符串表示清空磁盘字段。 */
export interface GlobalLlmFormState {
  omlxUrl: string;
  omlxApiKey: string;
  omlxModel: string;
  ollamaUrl: string;
  ollamaApiKey: string;
  ollamaModel: string;
}

/** 与 `save_global_settings` 合并语义一致：仅 LLM 相关键。 */
export function emptyGlobalLlmForm(): GlobalLlmFormState {
  return {
    omlxUrl: "",
    omlxApiKey: "",
    omlxModel: "",
    ollamaUrl: "",
    ollamaApiKey: "",
    ollamaModel: "",
  };
}

export function globalLlmFormFromSettings(g: GlobalSettings): GlobalLlmFormState {
  return {
    omlxUrl: g.omlxUrl ?? "",
    omlxApiKey: g.omlxApiKey ?? "",
    omlxModel: g.omlxModel ?? "",
    ollamaUrl: g.ollamaUrl ?? "",
    ollamaApiKey: g.ollamaApiKey ?? "",
    ollamaModel: g.ollamaModel ?? "",
  };
}

/** 供 Tauri `save_global_settings` 调用（camelCase，空串清除）。 */
export function globalLlmFormToSavePayload(f: GlobalLlmFormState) {
  return {
    omlxUrl: f.omlxUrl,
    omlxApiKey: f.omlxApiKey,
    omlxModel: f.omlxModel,
    ollamaUrl: f.ollamaUrl,
    ollamaApiKey: f.ollamaApiKey,
    ollamaModel: f.ollamaModel,
  };
}
