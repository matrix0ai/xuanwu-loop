import * as Label from "@radix-ui/react-label";
import type { GlobalLlmFormState } from "../lib/globalLlmForm";
import {
  GLOBAL_LLM_FIELD_OMLX_API_KEY,
  GLOBAL_LLM_FIELD_OMLX_MODEL,
  GLOBAL_LLM_FIELD_OMLX_URL,
  GLOBAL_LLM_FIELD_OLLAMA_API_KEY,
  GLOBAL_LLM_FIELD_OLLAMA_MODEL,
  GLOBAL_LLM_FIELD_OLLAMA_URL,
} from "../lib/globalLlmFieldIds";

export interface GlobalLlmSettingsFieldsProps {
  state: GlobalLlmFormState;
  /** 局部更新全局 LLM 表单（与工作区/独立面板共用）。 */
  onPatch: (patch: Partial<GlobalLlmFormState>) => void;
}

/**
 * 可复用：oMLX / Ollama 写入 ~/.xuanwu/settings.toml（Radix Label + 统一字段样式）。
 */
export function GlobalLlmSettingsFields({ state, onPatch }: GlobalLlmSettingsFieldsProps) {
  return (
    <>
      <section className="radix-gs-card" aria-labelledby="global-llm-omlx-heading">
        <h3 id="global-llm-omlx-heading" className="radix-gs-card-title">
          全局 oMLX
        </h3>
        <p className="radix-gs-card-desc">
          OpenAI 兼容接口；留空则删除该项。环境变量优先。
        </p>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OMLX_URL}>
            基础 URL
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OMLX_URL}
            type="url"
            className="radix-gs-input"
            value={state.omlxUrl}
            onChange={(e) => onPatch({ omlxUrl: e.target.value })}
            placeholder="http://127.0.0.1:8989"
            autoComplete="off"
          />
        </div>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OMLX_MODEL}>
            默认模型 id
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OMLX_MODEL}
            type="text"
            className="radix-gs-input"
            value={state.omlxModel}
            onChange={(e) => onPatch({ omlxModel: e.target.value })}
            placeholder="留空则从 /v1/models 推断"
            autoComplete="off"
          />
        </div>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OMLX_API_KEY}>
            API Key
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OMLX_API_KEY}
            type="password"
            className="radix-gs-input"
            value={state.omlxApiKey}
            onChange={(e) => onPatch({ omlxApiKey: e.target.value })}
            placeholder="Bearer 令牌"
            autoComplete="off"
          />
        </div>
      </section>

      <section className="radix-gs-card" aria-labelledby="global-llm-ollama-heading">
        <h3 id="global-llm-ollama-heading" className="radix-gs-card-title">
          全局 Ollama
        </h3>
        <p className="radix-gs-card-desc">
          本地或远程 Ollama HTTP API；API Key 仅在经网关时需要。环境变量优先。
        </p>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OLLAMA_URL}>
            基础 URL
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OLLAMA_URL}
            type="url"
            className="radix-gs-input"
            value={state.ollamaUrl}
            onChange={(e) => onPatch({ ollamaUrl: e.target.value })}
            placeholder="http://127.0.0.1:11434"
            autoComplete="off"
          />
        </div>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OLLAMA_MODEL}>
            默认模型名
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OLLAMA_MODEL}
            type="text"
            className="radix-gs-input"
            value={state.ollamaModel}
            onChange={(e) => onPatch({ ollamaModel: e.target.value })}
            placeholder="留空则从 /api/tags 取第一个"
            autoComplete="off"
          />
        </div>
        <div className="radix-gs-field">
          <Label.Root className="radix-gs-label" htmlFor={GLOBAL_LLM_FIELD_OLLAMA_API_KEY}>
            API Key（可选）
          </Label.Root>
          <input
            id={GLOBAL_LLM_FIELD_OLLAMA_API_KEY}
            type="password"
            className="radix-gs-input"
            value={state.ollamaApiKey}
            onChange={(e) => onPatch({ ollamaApiKey: e.target.value })}
            placeholder="网关 Bearer"
            autoComplete="off"
          />
        </div>
      </section>
    </>
  );
}
