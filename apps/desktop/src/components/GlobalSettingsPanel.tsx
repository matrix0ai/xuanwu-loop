import { lazy, Suspense, useState, useEffect, useCallback } from "react";
import * as Dialog from "@radix-ui/react-dialog";
import * as Tabs from "@radix-ui/react-tabs";
import { invoke } from "@tauri-apps/api/core";
import type { GlobalSettings } from "../lib/globalSettings";
import {
  emptyGlobalLlmForm,
  globalLlmFormFromSettings,
  globalLlmFormToSavePayload,
  type GlobalLlmFormState,
} from "../lib/globalLlmForm";
import {
  CMD_GET_GLOBAL_SETTINGS_RAW,
  CMD_SAVE_GLOBAL_SETTINGS_RAW,
} from "../lib/globalSettingsIpc";
import { GlobalLlmSettingsFields } from "./GlobalLlmSettingsFields";
import { normalizeTheme, publishTheme, THEMES, type ThemeName } from "../lib/theme";

const GLOBAL_SETTINGS_PATH_LABEL = "~/.xuanwu/settings.toml";

const TAB_FORM = "form" as const;
const TAB_TOML = "toml" as const;
type SettingsTab = typeof TAB_FORM | typeof TAB_TOML;

const GlobalSettingsMonacoEditor = lazy(() => import("./GlobalSettingsMonacoEditor"));

export interface GlobalSettingsPanelProps {
  onClose: () => void;
  /** Called after a successful save. */
  onSaved?: () => void;
}

/**
 * Global settings: a form that merges into the file, or the whole file in Monaco.
 */
export function GlobalSettingsPanel({ onClose, onSaved }: GlobalSettingsPanelProps) {
  const [tab, setTab] = useState<SettingsTab>(TAB_FORM);
  const [globalLlm, setGlobalLlm] = useState<GlobalLlmFormState>(emptyGlobalLlmForm);
  const [theme, setThemeChoice] = useState<ThemeName>("xuanwu");
  const [overrides, setOverrides] = useState<string[]>([]);
  const [tomlText, setTomlText] = useState("");
  const [tomlDirty, setTomlDirty] = useState(false);
  const [tomlReady, setTomlReady] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);

  useEffect(() => {
    if (tab !== TAB_FORM) {
      return;
    }
    let cancelled = false;
    void invoke<GlobalSettings>("get_global_settings")
      .then((g) => {
        if (!cancelled) {
          setGlobalLlm(globalLlmFormFromSettings(g));
          setThemeChoice(normalizeTheme(g.theme));
          setLoadError(null);
        }
      })
      .catch((e) => {
        const message = e instanceof Error ? e.message : String(e);
        if (!cancelled) {
          setLoadError(message || "Could not read global settings");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [tab]);

  useEffect(() => {
    if (tab !== TAB_TOML) {
      setTomlReady(false);
      return;
    }
    let cancelled = false;
    setTomlReady(false);
    void invoke<string>(CMD_GET_GLOBAL_SETTINGS_RAW)
      .then((raw) => {
        if (!cancelled) {
          setTomlText(raw);
          setTomlDirty(false);
          setTomlReady(true);
          setLoadError(null);
        }
      })
      .catch((e) => {
        const message = e instanceof Error ? e.message : String(e);
        if (!cancelled) {
          setLoadError(message || "Could not read settings.toml");
          setTomlReady(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [tab]);

  useEffect(() => {
    void invoke<string[]>("get_env_overrides").then(setOverrides);
  }, []);

  const patchGlobalLlm = useCallback((patch: Partial<GlobalLlmFormState>) => {
    setGlobalLlm((prev) => ({ ...prev, ...patch }));
  }, []);

  const trySetTab = useCallback(
    (next: SettingsTab) => {
      if (tab === TAB_TOML && tomlDirty && next === TAB_FORM) {
        if (!window.confirm("Unsaved TOML changes will be lost. Switch to the form?")) {
          return;
        }
        setTomlDirty(false);
      }
      setTab(next);
    },
    [tab, tomlDirty],
  );

  const onTabsValueChange = useCallback(
    (value: string) => {
      const next = value === TAB_FORM ? TAB_FORM : TAB_TOML;
      trySetTab(next);
    },
    [trySetTab],
  );

  const handleReloadToml = async () => {
    setError(null);
    try {
      const raw = await invoke<string>(CMD_GET_GLOBAL_SETTINGS_RAW);
      setTomlText(raw);
      setTomlDirty(false);
      setTomlReady(true);
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "Reload failed");
    }
  };

  const handleSaveForm = async () => {
    setSaving(true);
    setError(null);
    try {
      await invoke("save_global_settings", { input: { ...globalLlmFormToSavePayload(globalLlm), theme } });
      await publishTheme();
      onSaved?.();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "Save failed");
    } finally {
      setSaving(false);
    }
  };

  const handleSaveToml = async () => {
    setSaving(true);
    setError(null);
    try {
      await invoke(CMD_SAVE_GLOBAL_SETTINGS_RAW, { content: tomlText });
      setTomlDirty(false);
      await publishTheme();
      onSaved?.();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "Save failed");
    } finally {
      setSaving(false);
    }
  };

  const handlePrimarySave = () => {
    if (tab === TAB_FORM) {
      void handleSaveForm();
    } else {
      void handleSaveToml();
    }
  };

  const onTomlChange = (next: string) => {
    setTomlText(next);
    setTomlDirty(true);
  };

  const contentClass =
    tab === TAB_TOML ? "radix-gs-content radix-gs-content--wide" : "radix-gs-content";

  return (
    <Dialog.Root
      open
      onOpenChange={(open) => {
        if (!open) {
          onClose();
        }
      }}
    >
      <Dialog.Portal>
        <Dialog.Overlay className="radix-gs-overlay" />
        <Dialog.Content className={contentClass}>
          <div className="radix-gs-header">
            <Dialog.Title className="radix-gs-title">Settings</Dialog.Title>
            <Dialog.Close type="button" className="radix-gs-close" aria-label="Close">
              ×
            </Dialog.Close>
          </div>

          <Tabs.Root className="radix-gs-tabs-root" value={tab} onValueChange={onTabsValueChange}>
            <Tabs.List className="radix-gs-tabs-list" aria-label="View">
              <Tabs.Trigger className="radix-gs-tabs-trigger" value={TAB_FORM}>
                Form
              </Tabs.Trigger>
              <Tabs.Trigger className="radix-gs-tabs-trigger" value={TAB_TOML}>
                settings.toml
              </Tabs.Trigger>
            </Tabs.List>

            <div className="radix-gs-scroll">
              <Dialog.Description className="radix-gs-meta">
                Saved in plain text to <code>{GLOBAL_SETTINGS_PATH_LABEL}</code>
              </Dialog.Description>

              {loadError ? (
                <p className="radix-gs-alert" role="alert">
                  Could not load: {loadError}
                </p>
              ) : null}

              <Tabs.Content value={TAB_FORM}>
                <fieldset className="radix-gs-group">
                  <legend>Appearance</legend>
                  <div className="radix-gs-field">
                    <label className="radix-gs-label" htmlFor="settings-theme">
                      Theme
                    </label>
                    <select
                      id="settings-theme"
                      className="radix-gs-input"
                      value={theme}
                      onChange={(e) => setThemeChoice(normalizeTheme(e.target.value))}
                    >
                      {THEMES.map((t) => (
                        <option key={t.value} value={t.value}>
                          {t.label}
                        </option>
                      ))}
                    </select>
                  </div>
                </fieldset>
                <GlobalLlmSettingsFields state={globalLlm} onPatch={patchGlobalLlm} overrides={overrides} />
              </Tabs.Content>

              <Tabs.Content value={TAB_TOML}>
                <p className="radix-gs-monaco-hint">
                  TOML is checked before saving.
                </p>
                <div className="radix-gs-monaco-toolbar">
                  <button
                    type="button"
                    className="radix-gs-btn"
                    onClick={() => void handleReloadToml()}
                  >
                    Reload from disk
                  </button>
                  {tomlDirty ? <span className="radix-gs-dirty">Unsaved</span> : null}
                </div>
                <Suspense fallback={<div className="radix-gs-monaco-loading">Loading editor…</div>}>
                  <GlobalSettingsMonacoEditor value={tomlText} onChange={onTomlChange} />
                </Suspense>
              </Tabs.Content>

              {error ? (
                <p className="radix-gs-alert" role="alert">
                  {error}
                </p>
              ) : null}
            </div>
          </Tabs.Root>

          <div className="radix-gs-footer">
            <Dialog.Close asChild>
              <button type="button" className="radix-gs-btn">
                Cancel
              </button>
            </Dialog.Close>
            <button
              type="button"
              className="radix-gs-btn radix-gs-btn--primary"
              onClick={() => void handlePrimarySave()}
              disabled={saving || (tab === TAB_TOML && (!tomlReady || !tomlDirty))}
            >
              {saving ? "Saving…" : tab === TAB_TOML ? "Save TOML" : "Save"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
