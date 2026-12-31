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
import {
  XUANWU_OLLAMA_API_KEY_ENV,
  XUANWU_OLLAMA_MODEL_ENV,
  XUANWU_OLLAMA_URL_ENV,
  XUANWU_OMLX_API_KEY_ENV,
  XUANWU_OMLX_MODEL_ENV,
  XUANWU_OMLX_URL_ENV,
} from "../lib/xuanwuEnv";
import { GlobalLlmSettingsFields } from "./GlobalLlmSettingsFields";

const GLOBAL_SETTINGS_PATH_LABEL = "~/.xuanwu/settings.toml";

const TAB_FORM = "form" as const;
const TAB_TOML = "toml" as const;
type SettingsTab = typeof TAB_FORM | typeof TAB_TOML;

const GlobalSettingsMonacoEditor = lazy(() => import("./GlobalSettingsMonacoEditor"));

export interface GlobalSettingsPanelProps {
  onClose: () => void;
  /** 保存成功后回调（例如父级刷新生效配置）。 */
  onSaved?: () => void;
}

/**
 * 应用内编辑全局配置：Radix Dialog + Tabs；表单合并写入或 Monaco 整文件保存。
 */
export function GlobalSettingsPanel({ onClose, onSaved }: GlobalSettingsPanelProps) {
  const [tab, setTab] = useState<SettingsTab>(TAB_FORM);
  const [globalLlm, setGlobalLlm] = useState<GlobalLlmFormState>(emptyGlobalLlmForm);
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
          setLoadError(null);
        }
      })
      .catch((e) => {
        const message = e instanceof Error ? e.message : String(e);
        if (!cancelled) {
          setLoadError(message || "无法读取全局设置");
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
          setLoadError(message || "无法读取 settings.toml");
          setTomlReady(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [tab]);

  const patchGlobalLlm = useCallback((patch: Partial<GlobalLlmFormState>) => {
    setGlobalLlm((prev) => ({ ...prev, ...patch }));
  }, []);

  const trySetTab = useCallback(
    (next: SettingsTab) => {
      if (tab === TAB_TOML && tomlDirty && next === TAB_FORM) {
        if (!window.confirm("未保存的 TOML 修改将丢失，是否切换到表单？")) {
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
      setError(message || "重新加载失败");
    }
  };

  const handleSaveForm = async () => {
    setSaving(true);
    setError(null);
    try {
      await invoke("save_global_settings", globalLlmFormToSavePayload(globalLlm));
      onSaved?.();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "保存失败");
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
      onSaved?.();
      onClose();
    } catch (e) {
      const message = e instanceof Error ? e.message : String(e);
      setError(message || "保存失败");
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
            <Dialog.Title className="radix-gs-title">全局设置</Dialog.Title>
            <Dialog.Close type="button" className="radix-gs-close" aria-label="关闭">
              ×
            </Dialog.Close>
          </div>

          <Tabs.Root className="radix-gs-tabs-root" value={tab} onValueChange={onTabsValueChange}>
            <Tabs.List className="radix-gs-tabs-list" aria-label="视图">
              <Tabs.Trigger className="radix-gs-tabs-trigger" value={TAB_FORM}>
                表单
              </Tabs.Trigger>
              <Tabs.Trigger className="radix-gs-tabs-trigger" value={TAB_TOML}>
                settings.toml（Monaco）
              </Tabs.Trigger>
            </Tabs.List>

            <div className="radix-gs-scroll">
              <Dialog.Description className="radix-gs-meta">
                配置文件路径 <code>{GLOBAL_SETTINGS_PATH_LABEL}</code>
                <br />
                本机明文存储，请勿提交到 Git。
              </Dialog.Description>

              <div className="radix-gs-callout" role="note">
                若已设置下列环境变量，将<strong>优先于</strong>文件中的值：
                <br />
                <code>{XUANWU_OMLX_URL_ENV}</code>、<code>{XUANWU_OMLX_API_KEY_ENV}</code>、
                <code>{XUANWU_OMLX_MODEL_ENV}</code>、<code>{XUANWU_OLLAMA_URL_ENV}</code>、
                <code>{XUANWU_OLLAMA_API_KEY_ENV}</code>、<code>{XUANWU_OLLAMA_MODEL_ENV}</code>
              </div>

              {loadError ? (
                <p className="radix-gs-alert" role="alert">
                  加载问题：{loadError}
                </p>
              ) : null}

              <Tabs.Content value={TAB_FORM}>
                <GlobalLlmSettingsFields state={globalLlm} onPatch={patchGlobalLlm} />
              </Tabs.Content>

              <Tabs.Content value={TAB_TOML}>
                <p className="radix-gs-monaco-hint">
                  保存前由后端校验 TOML；高亮为 YAML 模式（近似键值）。未保存切换回表单将询问确认。
                </p>
                <div className="radix-gs-monaco-toolbar">
                  <button
                    type="button"
                    className="radix-gs-btn"
                    onClick={() => void handleReloadToml()}
                  >
                    从磁盘重新加载
                  </button>
                  {tomlDirty ? <span className="radix-gs-dirty">未保存</span> : null}
                </div>
                <Suspense fallback={<div className="radix-gs-monaco-loading">加载 Monaco 编辑器…</div>}>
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
                取消
              </button>
            </Dialog.Close>
            <button
              type="button"
              className="radix-gs-btn radix-gs-btn--primary"
              onClick={() => void handlePrimarySave()}
              disabled={saving || (tab === TAB_TOML && (!tomlReady || !tomlDirty))}
            >
              {saving ? "保存中…" : tab === TAB_TOML ? "保存 TOML" : "保存"}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
