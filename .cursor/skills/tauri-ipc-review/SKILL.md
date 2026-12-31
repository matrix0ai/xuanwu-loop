---
name: tauri-ipc-review
description: >-
  Enforces Tauri v2 frontend↔Rust IPC contracts before finishing edits. Use when
  changing TypeScript/JavaScript files that call invoke() or Rust files that
  define #[tauri::command] in apps/desktop; when adding or renaming IPC payloads;
  or when the user mentions Tauri invoke, IPC, or camelCase/snake_case mismatches.
---

# Tauri TS ↔ Rust IPC 边界审阅

在**合并或结束**对下列路径的修改前，必须执行本清单（可自检，也可对用户做简短复核说明）：

- `apps/desktop/src/**/*.ts`
- `apps/desktop/src/**/*.tsx`
- `apps/desktop/src-tauri/src/**/*.rs`

## 1. 默认命名规则（最易踩坑）

[Tauri 2 约定](https://v2.tauri.app/develop/calling-rust)：前端 `invoke` 的负载键名使用 **camelCase**，Rust 侧 **`#[tauri::command]` 的每个独立参数名必须是 snake_case**，框架会把 `taskId` → `task_id`、`tasksJson` → `tasks_json`。

**禁止**在 Rust 命令函数里使用 `preferredCli`、`tasksJson`、`llmProvider` 这类 **camelCase 参数名**，否则反序列化可能对不上，表现为「静默失败、空字符串、invoke 报错」。

**正确示例：**

```rust
#[tauri::command]
async fn save_workspace_data(cwd: String, tasks_json: String) -> Result<(), String> { ... }
```

```ts
await invoke("save_workspace_data", { cwd, tasksJson: JSON.stringify(tasks) });
```

## 2. 结构体参数

若命令接收 **一个** `Deserialize` 结构体，且前端发 camelCase，则该类型必须有：

```rust
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MyInput { pub task_id: String }
```

前端 `{ taskId: "..." }` 才会落到 `task_id`。

## 3. 显式例外

仅当整段命令加了 `#[tauri::command(rename_all = "snake_case")]` 时，前端才应传 **snake_case** 键（与官方文档一致）。本仓库默认不用该模式；新增命令时不要混用两种风格。

## 4. 修改后必做验证

- 触及 `src-tauri`：`cd apps/desktop/src-tauri && cargo check`（有测试则 `cargo test`）。
- 新增或改名 `invoke` / 命令名：对照 `lib.rs` 里 `generate_handler![...]`，确认已注册且**拼写一致**。

## 5. 快速收集 invoke 清单（可选）

在仓库根：

```bash
rg 'invoke\(' apps/desktop/src --glob '*.{ts,tsx}'
rg '#\[tauri::command\]' apps/desktop/src-tauri/src --glob '*.rs'
```

逐条核对：每个 `invoke("cmd", { ... })` 的键与对应 Rust 形参 / 结构体字段是否满足第 1–3 节。
