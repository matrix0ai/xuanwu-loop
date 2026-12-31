import { createRequire } from "node:module";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;

const require = createRequire(import.meta.url);
// CJS 默认导出：在 ESM 配置里用 require 拿到实际 plugin 函数。
const monacoEditorPlugin = require("vite-plugin-monaco-editor")
  .default as (opts?: { languageWorkers?: string[] }) => object;

// https://vite.dev/config/
export default defineConfig(async () => {
  return {
    plugins: [
      react(),
      // Monaco：仅基础 worker；settings.toml 使用 yaml 高亮近似键值。
      monacoEditorPlugin({ languageWorkers: ["editorWorkerService"] }),
    ],
    optimizeDeps: {
      include: ["monaco-editor"],
    },

    test: {
      environment: "node",
      include: ["src/**/*.test.ts"],
    },

    clearScreen: false,
    server: {
      port: 1420,
      strictPort: true,
      host: host || false,
      hmr: host
        ? {
            protocol: "ws",
            host,
            port: 1421,
          }
        : undefined,
      watch: {
        ignored: ["**/src-tauri/**"],
      },
    },
  };
});
