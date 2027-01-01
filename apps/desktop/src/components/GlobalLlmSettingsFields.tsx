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
import {
  XUANWU_OLLAMA_API_KEY_ENV,
  XUANWU_OLLAMA_MODEL_ENV,
  XUANWU_OLLAMA_URL_ENV,
  XUANWU_OMLX_API_KEY_ENV,
  XUANWU_OMLX_MODEL_ENV,
  XUANWU_OMLX_URL_ENV,
} from "../lib/xuanwuEnv";

export interface GlobalLlmSettingsFieldsProps {
  state: GlobalLlmFormState;
  /** 局部更新全局 LLM 表单（与工作区/独立面板共用）。 */
  onPatch: (patch: Partial<GlobalLlmFormState>) => void;
  /** Names of the environment variables that are set and so override a field. */
  overrides: readonly string[];
}

interface Field {
  key: keyof GlobalLlmFormState;
  id: string;
  label: string;
  type: "url" | "text" | "password";
  placeholder: string;
  env: string;
}

const BACKENDS: { name: string; fields: Field[] }[] = [
  {
    name: "oMLX",
    fields: [
      { key: "omlxUrl", id: GLOBAL_LLM_FIELD_OMLX_URL, label: "Base URL", type: "url", placeholder: "http://127.0.0.1:8989", env: XUANWU_OMLX_URL_ENV },
      { key: "omlxModel", id: GLOBAL_LLM_FIELD_OMLX_MODEL, label: "Model", type: "text", placeholder: "From /v1/models", env: XUANWU_OMLX_MODEL_ENV },
      { key: "omlxApiKey", id: GLOBAL_LLM_FIELD_OMLX_API_KEY, label: "API key", type: "password", placeholder: "None", env: XUANWU_OMLX_API_KEY_ENV },
    ],
  },
  {
    name: "Ollama",
    fields: [
      { key: "ollamaUrl", id: GLOBAL_LLM_FIELD_OLLAMA_URL, label: "Base URL", type: "url", placeholder: "http://127.0.0.1:11434", env: XUANWU_OLLAMA_URL_ENV },
      { key: "ollamaModel", id: GLOBAL_LLM_FIELD_OLLAMA_MODEL, label: "Model", type: "text", placeholder: "First from /api/tags", env: XUANWU_OLLAMA_MODEL_ENV },
      { key: "ollamaApiKey", id: GLOBAL_LLM_FIELD_OLLAMA_API_KEY, label: "API key", type: "password", placeholder: "None", env: XUANWU_OLLAMA_API_KEY_ENV },
    ],
  },
];

/** oMLX and Ollama endpoints, written to ~/.xuanwu/settings.toml. */
export function GlobalLlmSettingsFields({ state, onPatch, overrides }: GlobalLlmSettingsFieldsProps) {
  return (
    <>
      {BACKENDS.map((backend) => (
        <fieldset key={backend.name} className="radix-gs-group">
          <legend>{backend.name}</legend>
          {backend.fields.map((f) => (
            <div key={f.id} className="radix-gs-field">
              <Label.Root className="radix-gs-label" htmlFor={f.id}>
                {f.label}
              </Label.Root>
              <input
                id={f.id}
                type={f.type}
                className="radix-gs-input"
                value={state[f.key]}
                onChange={(e) => onPatch({ [f.key]: e.target.value })}
                placeholder={f.placeholder}
                autoComplete="off"
              />
              {overrides.includes(f.env) ? (
                <p className="radix-gs-override">
                  Overridden by <code>{f.env}</code>
                </p>
              ) : null}
            </div>
          ))}
        </fieldset>
      ))}
    </>
  );
}
