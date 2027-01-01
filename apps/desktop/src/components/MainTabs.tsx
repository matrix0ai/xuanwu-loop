import { useEffect, useState, type ReactNode } from "react";
import Editor, { DiffEditor } from "@monaco-editor/react";
import { invoke } from "@tauri-apps/api/core";
import { TERMINAL_TAB, tabId, type TabState, type ViewTab } from "../lib/mainTabs";
import { defineMonacoThemes, useTheme } from "../lib/theme";

const OPTIONS = { readOnly: true, minimap: { enabled: false }, fontSize: 13, automaticLayout: true };

interface Contents {
  current: string;
  head: string;
}

function FileView({ tab }: { tab: ViewTab }) {
  const theme = useTheme();
  const [contents, setContents] = useState<Contents | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stale = false;
    invoke<Contents>("read_project_file", { path: tab.path, withHead: tab.kind === "diff" })
      .then((c) => !stale && setContents(c))
      .catch((e) => !stale && setError(String(e)));
    return () => {
      stale = true;
    };
  }, [tab.kind, tab.path]);

  if (error) return <p className="settings-error">{error}</p>;
  if (!contents) return <p className="empty-log">Loading…</p>;
  // Monaco picks the language from the path's extension.
  return tab.kind === "diff" ? (
    <DiffEditor
      theme={theme}
      beforeMount={defineMonacoThemes}
      original={contents.head}
      modified={contents.current}
      originalModelPath={`head/${tab.path}`}
      modifiedModelPath={`work/${tab.path}`}
      options={OPTIONS}
    />
  ) : (
    <Editor theme={theme} beforeMount={defineMonacoThemes} path={tab.path} value={contents.current} options={OPTIONS} />
  );
}

interface MainTabsProps {
  state: TabState;
  terminalLabel: string;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  /** The terminal stays mounted under the other tabs, so its size and state are kept. */
  children: ReactNode;
}

export function MainTabs({ state, terminalLabel, onSelect, onClose, children }: MainTabsProps) {
  const current = state.tabs.find((t) => tabId(t) === state.active);
  return (
    <>
      <header className="main-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={!current}
          className="main-tab"
          onClick={() => onSelect(TERMINAL_TAB)}
        >
          {terminalLabel}
        </button>
        {state.tabs.map((tab) => {
          const id = tabId(tab);
          const name = tab.path.split("/").pop();
          return (
            <span key={id} className="main-tab-group">
              <button
                type="button"
                role="tab"
                aria-selected={state.active === id}
                className="main-tab"
                title={tab.path}
                onClick={() => onSelect(id)}
              >
                {tab.kind === "diff" ? `diff: ${name}` : name}
              </button>
              <button type="button" className="main-tab-close" aria-label={`Close ${name}`} onClick={() => onClose(id)}>
                ×
              </button>
            </span>
          );
        })}
      </header>
      <section className="terminal-view">
        {children}
        {current ? (
          <div className="main-tab-view">
            <FileView key={state.active} tab={current} />
          </div>
        ) : null}
      </section>
    </>
  );
}
