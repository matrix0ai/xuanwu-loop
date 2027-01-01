import { defineMonacoThemes, useTheme } from "../lib/theme";
import Editor from "@monaco-editor/react";

/** Monaco 无内置 TOML；yaml 高亮对 `key = "value"` 仍有一定可读性。 */
export const GLOBAL_SETTINGS_MONACO_LANGUAGE = "yaml" as const;

const GLOBAL_SETTINGS_MONACO_HEIGHT = "420px";

export interface GlobalSettingsMonacoEditorProps {
  value: string;
  onChange: (next: string) => void;
}

/**
 * 内嵌 Monaco，编辑 ~/.xuanwu/settings.toml 原文。
 */
export default function GlobalSettingsMonacoEditor({ value, onChange }: GlobalSettingsMonacoEditorProps) {
  const theme = useTheme();
  return (
    <div className="radix-gs-monaco-wrap">
      <Editor
        height={GLOBAL_SETTINGS_MONACO_HEIGHT}
        defaultLanguage={GLOBAL_SETTINGS_MONACO_LANGUAGE}
        theme={theme}
      beforeMount={defineMonacoThemes}
        value={value}
        onChange={(v) => onChange(v ?? "")}
        options={{
          minimap: { enabled: false },
          fontSize: 13,
          wordWrap: "on",
          scrollBeyondLastLine: false,
          tabSize: 2,
        }}
      />
    </div>
  );
}
