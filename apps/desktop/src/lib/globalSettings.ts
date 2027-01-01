/**
 * 与 Tauri `get_global_settings` / `save_global_settings` 返回及入参一致（camelCase）。
 */
export interface GlobalSettings {
  lastWorkspace?: string | null;
  omlxUrl?: string | null;
  omlxApiKey?: string | null;
  omlxModel?: string | null;
  ollamaUrl?: string | null;
  ollamaApiKey?: string | null;
  ollamaModel?: string | null;
  theme?: string | null;
}
