import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { PREFERRED_CLI_OPTIONS } from "../lib/preferredCli";
import { XUANWU_PREFERRED_CLI_ENV } from "../lib/xuanwuEnv";

export interface WorkspaceSettingsPanelProps {
  workspacePath: string;
  /** `settings.toml` 中持久化的值（表单绑定） */
  preferredCliFromFile: string;
  /** 当前是否由环境变量覆盖生效 */
  cliEnvOverrideActive: boolean;
  /** 实际 PTY 使用的值（只读提示） */
  effectivePreferredCli: string;
  onSettingsSaved: () => void;
  onClose: () => void;
}

/**
 * 工作区设置：将 `preferred_cli` 写入 `.xuanwu/settings.toml`。
 * 若进程存在合法的 `XUANWU_PREFERRED_CLI`，运行时仍以环境变量为准。
 */
export function WorkspaceSettingsPanel({
  workspacePath,
  preferredCliFromFile: initialFromFile,
  cliEnvOverrideActive,
  effectivePreferredCli,
  onSettingsSaved,
  onClose,
}: WorkspaceSettingsPanelProps) {
  const [selected, setSelected] = useState<string>(initialFromFile);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setSelected(initialFromFile);
  }, [initialFromFile]);

  const handleSave = async () => {
    setSaving(true);
    setError(null);
    try {
      await invoke("save_workspace_settings", {
        cwd: workspacePath,
        preferred_cli: selected,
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
            cliEnvOverrideActive ? "settings-env-banner active" : "settings-env-banner"
          }
        >
          {cliEnvOverrideActive ? (
            <>
              <strong>环境变量覆盖中：</strong>
              <code>{XUANWU_PREFERRED_CLI_ENV}</code> → <code>{effectivePreferredCli}</code>
              <span className="settings-env-note">
                （保存仍只更新 settings.toml；要按文件生效请取消该环境变量并重启应用）
              </span>
            </>
          ) : (
            <>
              可选：设置 <code>{XUANWU_PREFERRED_CLI_ENV}</code>（auto / cursor / claude / codex /
              shell）可在运行时覆盖上述文件。
            </>
          )}
        </div>

        <fieldset className="settings-fieldset">
          <legend>默认终端 CLI（文件）</legend>
          {PREFERRED_CLI_OPTIONS.map((opt) => (
            <label key={opt.value} className="settings-radio-row">
              <input
                type="radio"
                name="preferred_cli"
                value={opt.value}
                checked={selected === opt.value}
                onChange={() => setSelected(opt.value)}
              />
              <span className="settings-radio-body">
                <span className="settings-radio-label">{opt.label}</span>
                <span className="settings-radio-desc">{opt.description}</span>
              </span>
            </label>
          ))}
        </fieldset>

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
            {saving ? "保存中…" : "保存并重启终端"}
          </button>
        </div>
      </div>
    </div>
  );
}
