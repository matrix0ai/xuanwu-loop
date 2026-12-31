import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PREFERRED_CLI_OPTIONS } from "../lib/preferredCli";
import { LLM_PROVIDER_OPTIONS } from "../lib/llmProviders";
import {
  XUANWU_LLM_PROVIDER_ENV,
  XUANWU_OLLAMA_API_KEY_ENV,
  XUANWU_OLLAMA_MODEL_ENV,
  XUANWU_OLLAMA_URL_ENV,
  XUANWU_OMLX_API_KEY_ENV,
  XUANWU_OMLX_MODEL_ENV,
  XUANWU_OMLX_URL_ENV,
  XUANWU_PREFERRED_CLI_ENV,
} from "../lib/xuanwuEnv";
import type { GlobalSettings } from "../lib/globalSettings";
import {
  emptyGlobalLlmForm,
  globalLlmFormFromSettings,
  globalLlmFormToSavePayload,
  type GlobalLlmFormState,
} from "../lib/globalLlmForm";
import { GlobalLlmSettingsFields } from "./GlobalLlmSettingsFields";

export interface WorkspaceSettingsPanelProps {
  workspacePath: string;
  /** `settings.toml` 中持久化的值（表单绑定） */
  preferredCliFromFile: string;
  llmProviderFromFile: string;
  /** 当前是否由环境变量覆盖生效 */
  cliEnvOverrideActive: boolean;
  llmEnvOverrideActive: boolean;
  /** 实际 PTY 使用的值（只读提示） */
  effectivePreferredCli: string;
  effectiveLlmProvider: string;
  onSettingsSaved: () => void;
  onClose: () => void;
}

/**
 * 工作区设置：将 `preferred_cli` 和 `llm_provider` 写入 `.xuanwu/settings.toml`。
 */
export function WorkspaceSettingsPanel({
  workspacePath,
  preferredCliFromFile: initialCliFromFile,
  llmProviderFromFile: initialLlmFromFile,
  cliEnvOverrideActive,
  llmEnvOverrideActive,
  effectivePreferredCli,
  effectiveLlmProvider,
  onSettingsSaved,
  onClose,
}: WorkspaceSettingsPanelProps) {
  const [selectedCli, setSelectedCli] = useState<string>(initialCliFromFile);
  const [selectedLlm, setSelectedLlm] = useState<string>(initialLlmFromFile);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [globalLlm, setGlobalLlm] = useState<GlobalLlmFormState>(emptyGlobalLlmForm);

  useEffect(() => {
    setSelectedCli(initialCliFromFile);
    setSelectedLlm(initialLlmFromFile);
  }, [initialCliFromFile, initialLlmFromFile]);

  useEffect(() => {
    let cancelled = false;
    void invoke<GlobalSettings>("get_global_settings").then((g) => {
      if (!cancelled) {
        setGlobalLlm(globalLlmFormFromSettings(g));
      }
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const patchGlobalLlm = (patch: Partial<GlobalLlmFormState>) => {
    setGlobalLlm((prev) => ({ ...prev, ...patch }));
  };

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await invoke("save_workspace_settings", {
        cwd: workspacePath,
        preferredCli: selectedCli,
        llmProvider: selectedLlm,
      });
      await invoke("save_global_settings", globalLlmFormToSavePayload(globalLlm));
      onSettingsSaved();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "保存失败");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="settings-overlay" role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <div className="settings-panel">
        <div className="settings-panel-header">
          <h2 id="settings-title">工作区设置</h2>
          <button type="button" className="settings-close-btn" onClick={onClose} aria-label="关闭">
            ×
          </button>
        </div>
        <p className="settings-path">
          以下选项写入 <code>.xuanwu/settings.toml</code>
        </p>
        <p className="settings-workspace-path">
          <code>{workspacePath}</code>
        </p>

        <div
          className={
            (cliEnvOverrideActive || llmEnvOverrideActive) ? "settings-env-banner active" : "settings-env-banner"
          }
        >
          {cliEnvOverrideActive && (
            <div className="env-item">
              <strong>CLI 环境变量覆盖中：</strong>
              <code>{XUANWU_PREFERRED_CLI_ENV}</code> → <code>{effectivePreferredCli}</code>
            </div>
          )}
          {llmEnvOverrideActive && (
            <div className="env-item">
              <strong>LLM 环境变量覆盖中：</strong>
              <code>{XUANWU_LLM_PROVIDER_ENV}</code> → <code>{effectiveLlmProvider}</code>
            </div>
          )}
          {(cliEnvOverrideActive || llmEnvOverrideActive) ? (
            <span className="settings-env-note">
              （保存仍只更新 settings.toml；要按文件生效请取消环境变量并重启）
            </span>
          ) : (
            <>
              提示：设置 <code>{XUANWU_PREFERRED_CLI_ENV}</code> 或 <code>{XUANWU_LLM_PROVIDER_ENV}</code> 可运行时覆盖；{" "}
              <code>{XUANWU_OMLX_URL_ENV}</code> / <code>{XUANWU_OMLX_API_KEY_ENV}</code> / <code>{XUANWU_OMLX_MODEL_ENV}</code>、
              <code>{XUANWU_OLLAMA_URL_ENV}</code> / <code>{XUANWU_OLLAMA_API_KEY_ENV}</code> / <code>{XUANWU_OLLAMA_MODEL_ENV}</code>{" "}
              会覆盖下方全局文件中的对应项。
            </>
          )}
        </div>

        <GlobalLlmSettingsFields state={globalLlm} onPatch={patchGlobalLlm} />

        <div className="settings-columns">
          <fieldset className="settings-fieldset">
            <legend>默认终端 CLI（文件）</legend>
            {PREFERRED_CLI_OPTIONS.map((opt) => (
              <label key={opt.value} className="settings-radio-row">
                <input
                  type="radio"
                  name="preferred_cli"
                  value={opt.value}
                  checked={selectedCli === opt.value}
                  onChange={() => setSelectedCli(opt.value)}
                />
                <span className="settings-radio-body">
                  <span className="settings-radio-label">{opt.label}</span>
                  <span className="settings-radio-desc">{opt.description}</span>
                </span>
              </label>
            ))}
          </fieldset>

          <fieldset className="settings-fieldset">
            <legend>AI 推理后端（文件）</legend>
            {LLM_PROVIDER_OPTIONS.map((opt) => (
              <label key={opt.value} className="settings-radio-row">
                <input
                  type="radio"
                  name="llm_provider"
                  value={opt.value}
                  checked={selectedLlm === opt.value}
                  onChange={() => setSelectedLlm(opt.value)}
                />
                <span className="settings-radio-body">
                  <span className="settings-radio-label">{opt.label}</span>
                  <span className="settings-radio-desc">{opt.description}</span>
                </span>
              </label>
            ))}
          </fieldset>
        </div>

        {error ? <p className="settings-error">{error}</p> : null}

        <div className="settings-actions">
          <button type="button" className="settings-btn secondary" onClick={onClose}>
            取消
          </button>
          <button
            type="button"
            className="settings-btn primary"
            onClick={() => void handleSave()}
            disabled={saving}
          >
            {saving ? "保存中…" : "保存并重启"}
          </button>
        </div>
      </div>
    </div>
  );
}
