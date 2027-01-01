import { useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { Monaco } from "@monaco-editor/react";
import type { GlobalSettings } from "./globalSettings";

/** RFC 0019 */
export const THEMES = [
  { value: "xuanwu", label: "Xuanwu (玄武)" },
  { value: "midnight", label: "Midnight" },
] as const;

export type ThemeName = (typeof THEMES)[number]["value"];

export function normalizeTheme(value: string | null | undefined): ThemeName {
  return value === "midnight" ? "midnight" : "xuanwu";
}

const THEME_EVENT = "theme_changed";

function setTheme(theme: ThemeName) {
  document.documentElement.dataset.theme = theme;
}

/** Applies the saved theme here and tells the other windows. */
export async function publishTheme() {
  const settings = await invoke<GlobalSettings>("get_global_settings");
  const theme = normalizeTheme(settings.theme);
  setTheme(theme);
  await emit(THEME_EVENT, theme);
}

export async function initTheme() {
  void getCurrentWebviewWindow().listen<string>(THEME_EVENT, (e) => setTheme(normalizeTheme(e.payload)));
  setTheme(normalizeTheme((await invoke<GlobalSettings>("get_global_settings")).theme));
}

function subscribe(onChange: () => void) {
  const observer = new MutationObserver(onChange);
  observer.observe(document.documentElement, { attributeFilter: ["data-theme"] });
  return () => observer.disconnect();
}

export function useTheme(): ThemeName {
  return useSyncExternalStore(subscribe, () => normalizeTheme(document.documentElement.dataset.theme));
}

const cssColor = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

/** ANSI colours; ground, text and cursor come from the stylesheet. */
const ANSI: Record<ThemeName, Record<string, string>> = {
  xuanwu: {
    black: "#271a16", red: "#e8654a", green: "#86b57c", yellow: "#d8a13a",
    blue: "#7f9fc4", magenta: "#c58aa8", cyan: "#7db3a8", white: "#f3e6d0",
    brightBlack: "#7d685b",
  },
  midnight: {
    black: "#0f172a", red: "#ef4444", green: "#22c55e", yellow: "#eab308",
    blue: "#3b82f6", magenta: "#a855f7", cyan: "#06b6d4", white: "#f8fafc",
  },
};

export function terminalTheme(theme: ThemeName) {
  return {
    ...ANSI[theme],
    background: cssColor("--bg-deep"),
    foreground: cssColor("--text-main"),
    cursor: cssColor("--accent-gold"),
    selectionBackground: `${cssColor("--accent-gold")}4d`,
  };
}

export function defineMonacoThemes(monaco: Monaco) {
  const grounds = { xuanwu: ["#140d0b", "#1d1412"], midnight: ["#020617", "#0d1117"] } as const;
  for (const [name, [ground, line]] of Object.entries(grounds)) {
    monaco.editor.defineTheme(name, {
      base: "vs-dark",
      inherit: true,
      rules: [],
      colors: { "editor.background": ground, "editor.lineHighlightBackground": line },
    });
  }
}
