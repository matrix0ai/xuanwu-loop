/**
 * 与 `workspace_settings.rs` 中 `PREFERRED_CLI_ENV_KEY` 保持一致。
 * 设置后覆盖 `.xuanwu/settings.toml` 中的 `preferred_cli`（仅影响运行时的生效值）。
 */
export const XUANWU_PREFERRED_CLI_ENV = "XUANWU_PREFERRED_CLI";
export const XUANWU_LLM_PROVIDER_ENV = "XUANWU_LLM_PROVIDER";

/** 与 `ai_driver.rs` 一致：覆盖 Ollama 根 URL（默认 http://127.0.0.1:11434）。 */
export const XUANWU_OLLAMA_URL_ENV = "XUANWU_OLLAMA_URL";
/** 与 `ai_driver.rs` 一致：覆盖默认 Ollama 模型名（未设则列举 tags）。 */
export const XUANWU_OLLAMA_MODEL_ENV = "XUANWU_OLLAMA_MODEL";
/** 与 `ai_driver.rs` 一致：经网关访问 Ollama 时的 Bearer（本地直连通常不需要）。 */
export const XUANWU_OLLAMA_API_KEY_ENV = "XUANWU_OLLAMA_API_KEY";
/** 与 `ai_driver.rs` 一致：覆盖 oMLX OpenAI 兼容根 URL（默认 http://127.0.0.1:8989）。 */
export const XUANWU_OMLX_URL_ENV = "XUANWU_OMLX_URL";
/** 与 `ai_driver.rs` 一致：OpenAI 兼容接口 Bearer Token（`Authorization: Bearer …`）。 */
export const XUANWU_OMLX_API_KEY_ENV = "XUANWU_OMLX_API_KEY";
/** 与 `ai_driver.rs` 一致：覆盖默认 oMLX 模型 id。 */
export const XUANWU_OMLX_MODEL_ENV = "XUANWU_OMLX_MODEL";
