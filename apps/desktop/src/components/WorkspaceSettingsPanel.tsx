import { useState, useEffect } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import { invoke } from "@tauri-apps/api/core";
import { PREFERRED_CLI_OPTIONS } from "../lib/preferredCli";
import { LLM_PROVIDER_OPTIONS } from "../lib/llmProviders";
import { XUANWU_LLM_PROVIDER_ENV, XUANWU_PREFERRED_CLI_ENV } from "../lib/xuanwuEnv";
import "./globalSettingsDialog.css";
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

/** Project settings: `preferred_cli` and `llm_provider` in `.xuanwu/settings.toml`. */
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
  const [overrides, setOverrides] = useState<string[]>([]);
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

  useEffect(() => {
    void invoke<string[]>("get_env_overrides").then(setOverrides);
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
      await invoke("save_global_settings", { input: globalLlmFormToSavePayload(globalLlm) });
      onSettingsSaved();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "Save failed");
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog.Root
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="radix-gs-overlay" />
        <Dialog.Content className="radix-gs-content">
          <div className="radix-gs-header">
            <Dialog.Title className="radix-gs-title">Project settings</Dialog.Title>
            <Dialog.Close type="button" className="radix-gs-close" aria-label="Close">
              ×
            </Dialog.Close>
          </div>

          <div className="radix-gs-scroll">
            <Dialog.Description className="radix-gs-meta">
              Saved to <code>{workspacePath}/.xuanwu/settings.toml</code>
            </Dialog.Description>
            <fieldset className="radix-gs-group">
              <legend>Terminal CLI</legend>
              {cliEnvOverrideActive ? (
                <p className="radix-gs-override">
                  Overridden by <code>{XUANWU_PREFERRED_CLI_ENV}</code>: using <code>{effectivePreferredCli}</code>
                </p>
              ) : null}
              {PREFERRED_CLI_OPTIONS.map((opt) => (
                <label key={opt.value} className="radix-gs-radio">
                  <input
                    type="radio"
                    name="preferred_cli"
                    value={opt.value}
                    checked={selectedCli === opt.value}
                    onChange={() => setSelectedCli(opt.value)}
                  />
                  <span>
                    <span className="radix-gs-radio-label">{opt.label}</span>
                    <span className="radix-gs-radio-desc">{opt.description}</span>
                  </span>
                </label>
              ))}
            </fieldset>
            <fieldset className="radix-gs-group">
              <legend>Local model</legend>
              {llmEnvOverrideActive ? (
                <p className="radix-gs-override">
                  Overridden by <code>{XUANWU_LLM_PROVIDER_ENV}</code>: using <code>{effectiveLlmProvider}</code>
                </p>
              ) : null}
              {LLM_PROVIDER_OPTIONS.map((opt) => (
                <label key={opt.value} className="radix-gs-radio">
                  <input
                    type="radio"
                    name="llm_provider"
                    value={opt.value}
                    checked={selectedLlm === opt.value}
                    onChange={() => setSelectedLlm(opt.value)}
                  />
                  <span>
                    <span className="radix-gs-radio-label">{opt.label}</span>
                    <span className="radix-gs-radio-desc">{opt.description}</span>
                  </span>
                </label>
              ))}
            </fieldset>
            <p className="radix-gs-meta">Endpoints below apply to every project.</p>
            <GlobalLlmSettingsFields state={globalLlm} onPatch={patchGlobalLlm} overrides={overrides} />
            {error ? (
              <p className="radix-gs-alert" role="alert">
                {error}
              </p>
            ) : null}
          </div>

          <div className="radix-gs-footer">
            <Dialog.Close asChild>
              <button type="button" className="radix-gs-btn">
                Cancel
              </button>
            </Dialog.Close>
            <button
              type="button"
              className="radix-gs-btn radix-gs-btn--primary"
              onClick={() => void handleSave()}
              disabled={saving}
            >
              {saving ? "Saving…" : "Save"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
