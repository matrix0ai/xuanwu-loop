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
import { CMD_OPEN_GLOBAL_XUANWU_SETTINGS } from "../lib/tauriCommands";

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
  const [globalOmlxUrl, setGlobalOmlxUrl] = useState("");
  const [globalOmlxApiKey, setGlobalOmlxApiKey] = useState("");
  const [globalOmlxModel, setGlobalOmlxModel] = useState("");
  const [globalOllamaUrl, setGlobalOllamaUrl] = useState("");
  const [globalOllamaApiKey, setGlobalOllamaApiKey] = useState("");
  const [globalOllamaModel, setGlobalOllamaModel] = useState("");

  useEffect(() => {
    setSelectedCli(initialCliFromFile);
    setSelectedLlm(initialLlmFromFile);
  }, [initialCliFromFile, initialLlmFromFile]);

  useEffect(() => {
    let cancelled = false;
    void invoke<GlobalSettings>("get_global_settings").then((g) => {
      if (!cancelled) {
        setGlobalOmlxUrl(g.omlxUrl ?? "");
        setGlobalOmlxApiKey(g.omlxApiKey ?? "");
        setGlobalOmlxModel(g.omlxModel ?? "");
        setGlobalOllamaUrl(g.ollamaUrl ?? "");
        setGlobalOllamaApiKey(g.ollamaApiKey ?? "");
        setGlobalOllamaModel(g.ollamaModel ?? "");
      }
    });
    return () => {
      cancelled = true;
    };
  }, []);

  const handleOpenGlobalToml = async () => {
    setError(null);
    try {
      await invoke(CMD_OPEN_GLOBAL_XUANWU_SETTINGS);
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "无法打开全局设置文件");
    }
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
      await invoke("save_global_settings", {
        omlxUrl: globalOmlxUrl,
        omlxApiKey: globalOmlxApiKey,
        omlxModel: globalOmlxModel,
        ollamaUrl: globalOllamaUrl,
        ollamaApiKey: globalOllamaApiKey,
        ollamaModel: globalOllamaModel,
      });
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

        <div className="settings-global-open-row">
          <button type="button" className="settings-btn secondary" onClick={() => void handleOpenGlobalToml()}>
            打开全局 settings.toml
          </button>
          <span className="settings-global-open-hint">在用户默认编辑器中打开 ~/.xuanwu/settings.toml</span>
        </div>

        <fieldset className="settings-fieldset settings-global-llm">
          <legend>全局 oMLX（~/.xuanwu/settings.toml）</legend>
          <p className="settings-radio-desc" style={{ marginTop: 0 }}>
            OpenAI 兼容接口；留空则删除该项。环境变量优先。
          </p>
          <label className="settings-text-row">
            <span className="settings-text-label">基础 URL</span>
            <input
              type="url"
              className="settings-text-input"
              value={globalOmlxUrl}
              onChange={(e) => setGlobalOmlxUrl(e.target.value)}
              placeholder="http://127.0.0.1:8989"
              autoComplete="off"
            />
          </label>
          <label className="settings-text-row">
            <span className="settings-text-label">默认模型 id</span>
            <input
              type="text"
              className="settings-text-input"
              value={globalOmlxModel}
              onChange={(e) => setGlobalOmlxModel(e.target.value)}
              placeholder="留空则从 /v1/models 推断"
              autoComplete="off"
            />
          </label>
          <label className="settings-text-row">
            <span className="settings-text-label">API Key</span>
            <input
              type="password"
              className="settings-text-input"
              value={globalOmlxApiKey}
              onChange={(e) => setGlobalOmlxApiKey(e.target.value)}
              placeholder="Bearer 令牌"
              autoComplete="off"
            />
          </label>
        </fieldset>

        <fieldset className="settings-fieldset settings-global-llm">
          <legend>全局 Ollama（~/.xuanwu/settings.toml）</legend>
          <p className="settings-radio-desc" style={{ marginTop: 0 }}>
            本地或远程 Ollama HTTP API；API Key 仅在经网关时需要。环境变量优先。
          </p>
          <label className="settings-text-row">
            <span className="settings-text-label">基础 URL</span>
            <input
              type="url"
              className="settings-text-input"
              value={globalOllamaUrl}
              onChange={(e) => setGlobalOllamaUrl(e.target.value)}
              placeholder="http://127.0.0.1:11434"
              autoComplete="off"
            />
          </label>
          <label className="settings-text-row">
            <span className="settings-text-label">默认模型名</span>
            <input
              type="text"
              className="settings-text-input"
              value={globalOllamaModel}
              onChange={(e) => setGlobalOllamaModel(e.target.value)}
              placeholder="留空则从 /api/tags 取第一个"
              autoComplete="off"
            />
          </label>
          <label className="settings-text-row">
            <span className="settings-text-label">API Key（可选）</span>
            <input
              type="password"
              className="settings-text-input"
              value={globalOllamaApiKey}
              onChange={(e) => setGlobalOllamaApiKey(e.target.value)}
              placeholder="网关 Bearer"
              autoComplete="off"
            />
          </label>
        </fieldset>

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
