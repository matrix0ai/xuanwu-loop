# RFC 0008: In-App Global Settings UI

**Status:** Implemented
- **Created**: 2026-03-29
- **Revision**: 0.1

---

## 📖 Summary

Global LLM endpoints (`omlx_*`, `ollama_*`) in `~/.xuanwu/settings.toml` are edited **inside the desktop app** via a dedicated dialog (`GlobalSettingsPanel`):

- **表单** tab: shared fields (`GlobalLlmSettingsFields`) + `save_global_settings` merge write.
- **settings.toml（Monaco）** tab: full-file edit with `@monaco-editor/react` (Vite worker via `vite-plugin-monaco-editor`); **`get_global_settings_raw` / `save_global_settings_raw`** round-trip; backend validates TOML with `toml::Table` parse before overwrite.

The **primary** user flow does not rely on spawning the system default application for `settings.toml` (IDE/editor).

---

## 🎯 UX

- **Welcome / no workspace**: CTA opens `GlobalSettingsPanel` (load via `get_global_settings`, save via `save_global_settings` with LLM fields only; `last_workspace` untouched when omitted).
- **With workspace**: Sidebar **全局配置** opens the same panel; **工作区** settings still embed the same LLM fields via `GlobalLlmSettingsFields` to avoid duplicate logic.
- **Shell**: Modal uses **Radix UI** primitives (`@radix-ui/react-dialog`, `tabs`, `label`) + shared `globalSettingsDialog.css` (focus rings, tab underline, scroll region, footer); avoids hand-rolled overlay/focus trap only.
- **Environment variables** remain documented in-panel; runtime precedence unchanged (see RFC 0006).

---

## Layout (revision 0.2)

Global and workspace settings use one dialog shell with fixed header and footer. Fields are grouped by backend with one label column and full-width inputs. The environment-variable override is shown on the field it overrides, only when that variable is set, instead of one block listing every variable. API keys are masked. The theme choice (RFC 0019) is the first field of the global form. Interface text is English.

---

## 🔧 Implementation notes

- Shared pure helpers: `lib/globalLlmForm.ts` (+ Vitest); IPC consts in `lib/globalSettingsIpc.ts`.
- Syntax highlight: Monaco `yaml` mode as TOML approximation; workers limited to `editorWorkerService` for bundle size.
- Tauri command `open_global_xuanwu_settings` may remain for power users / automation; **frontend** does not depend on it after this RFC.

---

## 📚 Relations

- **0004**: Global file location & merge semantics.
- **0006**: oMLX/Ollama behavior and env overrides.
