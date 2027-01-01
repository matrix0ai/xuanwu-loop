import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { Terminal } from "./components/Terminal";
import { MainTabs } from "./components/MainTabs";
import { PaneSplitter } from "./components/PaneSplitter";
import { BlockedReason } from "./components/BlockedReason";
import { loopsLeft, maxLoopsFor } from "./lib/loopsLeft";
import { usePaneWidth } from "./lib/paneWidth";
import { closeTab, initialTabs, openTab } from "./lib/mainTabs";
import { Sidebar } from "./components/Sidebar";
import { AIDriverLog } from "./components/AIDriverLog";
import { WorkspaceSettingsPanel } from "./components/WorkspaceSettingsPanel";
import { GlobalSettingsPanel } from "./components/GlobalSettingsPanel";
import { WorkspaceOnboardingSelection } from "./components/WorkspaceOnboardingSelection";
import { TaskComposer } from "./components/TaskComposer";
import { PREFERRED_CLI_AUTO, PreferredCliValue } from "./lib/preferredCli";
import { LLM_PROVIDER_AUTO, LlmProviderValue } from "./lib/llmProviders";
import {
  formatLlmStatusLine,
  type LlmHealthEntry,
} from "./lib/aiDriverHealth";
import {
  extractAtReferences,
  referencesFromTaskParts,
} from "./lib/taskReferences";

import "./App.css";
import "./components/globalSettingsDialog.css";

/** 解析底部多行草稿：首行标题，其余合并为 notes（P-REFINE）。 */
function parseNewTaskDraft(raw: string): { title: string; notes?: string } {
  const t = raw.trim();
  if (!t) return { title: "New task" };
  const lines = t.split("\n");
  const title = lines[0]?.trim() || "New task";
  const rest = lines.slice(1).join("\n").trim();
  return rest ? { title, notes: rest } : { title };
}

/** 与 Rust `TaskRecord` / RFC 0009 / 0011 对齐（多余字段由磁盘往返保留）。 */
interface Task {
  id: string;
  title: string;
  notes?: string;
  /** RFC 0011 Phase B：显式引用路径（与正文 `@` 同步）。 */
  references?: string[];
  status: "running" | "queued" | "blocked" | "cancelled" | "done";
  maxLoops?: number;
  /** `<n>m`, `<n>h` or `<n>d` */
  every?: string;
  loopsUsed?: number;
  blockedReason?: string;
  source?: string;
  /** A schedule an agent asked for over MCP (RFC 0018). */
  everyPending?: string;
  enqueuedAt?: string;
  runStartedAt?: string;
}

interface WorkspaceSettingsSnapshot {
  preferredCli: string;
  llmProvider: string;
  effectivePreferredCli: string;
  effectiveLlmProvider: string;
  cliEnvOverrideActive: boolean;
  llmEnvOverrideActive: boolean;
  settingsExists: boolean;
}

function App() {
  const [openTasks, setOpenTasks] = useState<ReadonlySet<string>>(new Set());
  const toggleTask = (id: string) =>
    setOpenTasks((prev) => {
      const next = new Set(prev);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  const [deciding, setDeciding] = useState(false);
  useEffect(() => {
    const unlisten = getCurrentWebviewWindow().listen<boolean>("loop_deciding", (e) => setDeciding(e.payload));
    return () => {
      void unlisten.then((u) => u());
    };
  }, []);
  const [leftWidth, setLeftWidth] = usePaneWidth("left");
  const [rightWidth, setRightWidth] = usePaneWidth("right");
  const [workspacePath, setWorkspacePath] = useState<string | null>(null);
  const [pendingWorkspacePath, setPendingWorkspacePath] = useState<string | null>(null);
  
  const [preferredCliFromFile, setPreferredCliFromFile] = useState<string>(PREFERRED_CLI_AUTO);
  const [llmProviderFromFile, setLlmProviderFromFile] = useState<string>(LLM_PROVIDER_AUTO);
  const [effectivePreferredCli, setEffectivePreferredCli] = useState<string>(PREFERRED_CLI_AUTO);
  const [effectiveLlmProvider, setEffectiveLlmProvider] = useState<string>(LLM_PROVIDER_AUTO);
  const [cliEnvOverrideActive, setCliEnvOverrideActive] = useState(false);
  const [llmEnvOverrideActive, setLlmEnvOverrideActive] = useState(false);
  
  const [terminalEpoch, setTerminalEpoch] = useState(0);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [globalSettingsOpen, setGlobalSettingsOpen] = useState(false);
  const [onboardingError, setOnboardingError] = useState<string | null>(null);
  const [tasks, setTasks] = useState<Task[]>([]);
  /** 底部输入：首行为标题，其余为备注（RFC 0009 / P-REFINE）。 */
  const [newTaskDraft, setNewTaskDraft] = useState("");
  /** RFC 0011：侧边栏当前选中的文件（工作区相对路径）。 */
  const [activeFilePath, setActiveFilePath] = useState<string | null>(null);
  const [isInitializing, setIsInitializing] = useState(true);
  const [tabs, setTabs] = useState(initialTabs);
  const [llmHealth, setLlmHealth] = useState<LlmHealthEntry[]>([]);

  useEffect(() => {
    const init = async () => {
      try {
        const path = await invoke<string>("window_repo");
        const snap = await refreshWorkspaceSettings(path);
        if (snap.settingsExists) {
          await openWorkspacePath(path);
        } else {
          setPendingWorkspacePath(path);
        }
      } catch (e) {
        console.error("Failed to open project window", e);
      } finally {
        setIsInitializing(false);
      }
    };
    void init();
    // eslint-disable-next-line react-hooks/exhaustive-deps -- one-shot bootstrap on mount
  }, []);

  const applySettingsSnapshot = (s: WorkspaceSettingsSnapshot) => {
    setPreferredCliFromFile(s.preferredCli || PREFERRED_CLI_AUTO);
    setLlmProviderFromFile(s.llmProvider || LLM_PROVIDER_AUTO);
    setEffectivePreferredCli(s.effectivePreferredCli || PREFERRED_CLI_AUTO);
    setEffectiveLlmProvider(s.effectiveLlmProvider || LLM_PROVIDER_AUTO);
    setCliEnvOverrideActive(Boolean(s.cliEnvOverrideActive));
    setLlmEnvOverrideActive(Boolean(s.llmEnvOverrideActive));
  };

  const refreshWorkspaceSettings = async (path: string) => {
    try {
      const snap = await invoke<WorkspaceSettingsSnapshot>("get_workspace_settings", { cwd: path });
      applySettingsSnapshot(snap);
      return snap;
    } catch (e) {
      console.error("Could not load project settings:", e);
      const defaultSnap: WorkspaceSettingsSnapshot = {
        preferredCli: PREFERRED_CLI_AUTO,
        llmProvider: LLM_PROVIDER_AUTO,
        effectivePreferredCli: PREFERRED_CLI_AUTO,
        effectiveLlmProvider: LLM_PROVIDER_AUTO,
        cliEnvOverrideActive: false,
        llmEnvOverrideActive: false,
        settingsExists: false,
      };
      applySettingsSnapshot(defaultSnap);
      return defaultSnap;
    }
  };

  const loadWorkspaceData = async (path: string) => {
    try {
      const tasksJson = await invoke<string>("get_workspace_data", { cwd: path });
      const loadedTasks = JSON.parse(tasksJson);
      setTasks(loadedTasks);
    } catch (e) {
      console.error("Could not load project data:", e);
      setTasks([]);
    }
  };

  const openWorkspacePath = async (path: string) => {
    await refreshWorkspaceSettings(path);
    await loadWorkspaceData(path);
    setWorkspacePath(path);
    setActiveFilePath(null);
    setTerminalEpoch(0);
  };

  // Persistent Cache Sync (RFC 0004) + 保存后 Rust 侧可触发 0009 runner
  useEffect(() => {
    if (!workspacePath) return;
    const syncData = async () => {
      try {
        await invoke("save_workspace_data", {
          cwd: workspacePath,
          tasksJson: JSON.stringify(tasks),
        });
      } catch (e) {
        console.error("Failed to sync workspace data:", e);
      }
    };
    void syncData();
  }, [tasks, workspacePath]);

  /** 后端 task runner 更新 `task.toml` 后同步 UI（避免与本地状态不一致）。 */
  useEffect(() => {
    if (!workspacePath) return;
    const unlistenPromise = getCurrentWebviewWindow().listen<{ cwd: string; tasksJson: string }>(
      "workspace_tasks_updated",
      (event) => {
        if (event.payload.cwd !== workspacePath) return;
        try {
          const next = JSON.parse(event.payload.tasksJson) as Task[];
          setTasks(next);
        } catch (e) {
          console.error("Bad workspace_tasks_updated:", e);
        }
      }
    );
    return () => {
      unlistenPromise.then((u) => u());
    };
  }, [workspacePath]);

  /** 周期探测 oMLX（OpenAI 兼容）与 Ollama 是否可达，供 AI Driver 状态栏使用。 */
  useEffect(() => {
    if (!workspacePath) {
      setLlmHealth([]);
      return;
    }
    let cancelled = false;
    const poll = async () => {
      try {
        const rows = await invoke<LlmHealthEntry[]>("ai_driver_llm_health");
        if (!cancelled) {
          setLlmHealth(rows);
        }
      } catch (e) {
        console.error("ai_driver_llm_health failed:", e);
        if (!cancelled) {
          setLlmHealth([]);
        }
      }
    };
    void poll();
    const id = window.setInterval(() => void poll(), 20_000);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [workspacePath]);

  const handleOnboardingConfirm = async (cli: PreferredCliValue, llm: LlmProviderValue) => {
    if (!pendingWorkspacePath) return;
    setOnboardingError(null);
    try {
      // 1. Save chosen settings first
      await invoke("save_workspace_settings", {
        cwd: pendingWorkspacePath,
        preferredCli: cli,
        llmProvider: llm,
      });
      // 2. Open workspace session
      const path = pendingWorkspacePath;
      setPendingWorkspacePath(null);
      await openWorkspacePath(path);
    } catch (e) {
      const errMessage = e instanceof Error ? e.message : String(e);
      setOnboardingError(`Could not set up the project: ${errMessage}`);
      console.error("Failed to initialize workspace settings:", e);
    }
  };

  const handleSettingsSaved = () => {
    if (!workspacePath) return;
    void refreshWorkspaceSettings(workspacePath).then(() => {
      setTerminalEpoch((n) => n + 1);
    });
  };

  const handleGlobalSettingsSaved = () => {
    if (!workspacePath) return;
    void refreshWorkspaceSettings(workspacePath);
  };

  if (pendingWorkspacePath) {
    return (
      <WorkspaceOnboardingSelection 
        path={pendingWorkspacePath} 
        onConfirm={handleOnboardingConfirm}
        onCancel={() => void getCurrentWebviewWindow().close()}
        error={onboardingError}
      />
    );
  }

  if (isInitializing) {
    return <div className="onboarding-center"><p>Loading Xuanwu…</p></div>;
  }

  if (!workspacePath) {
    return <div className="onboarding-center"><p>No project folder for this window.</p></div>;
  }

  return (
    <div
      className="layout-container"
      style={{
        // The terminal column keeps the rest and may shrink.
        gridTemplateColumns: `${leftWidth}px 5px minmax(0, 1fr) 5px ${rightWidth}px`,
      }}
    >
      {globalSettingsOpen ? (
        <GlobalSettingsPanel
          onClose={() => setGlobalSettingsOpen(false)}
          onSaved={handleGlobalSettingsSaved}
        />
      ) : null}
      {settingsOpen ? (
        <WorkspaceSettingsPanel
          workspacePath={workspacePath}
          preferredCliFromFile={preferredCliFromFile}
          llmProviderFromFile={llmProviderFromFile}
          cliEnvOverrideActive={cliEnvOverrideActive}
          llmEnvOverrideActive={llmEnvOverrideActive}
          effectivePreferredCli={effectivePreferredCli}
          effectiveLlmProvider={effectiveLlmProvider}
          onSettingsSaved={handleSettingsSaved}
          onClose={() => setSettingsOpen(false)}
        />
      ) : null}

      <Sidebar 
        workspacePath={workspacePath}
        effectivePreferredCli={effectivePreferredCli}
        effectiveLlmProvider={effectiveLlmProvider}
        cliEnvOverrideActive={cliEnvOverrideActive}
        llmEnvOverrideActive={llmEnvOverrideActive}
        onOpenSettings={() => setSettingsOpen(true)}
        onOpenGlobalSettings={() => setGlobalSettingsOpen(true)}
        onActiveFileChange={(path) => {
          setActiveFilePath(path);
          if (path) setTabs((s) => openTab(s, { kind: "file", path }));
        }}
        onOpenDiff={(path) => setTabs((s) => openTab(s, { kind: "diff", path }))}
      />

      <PaneSplitter side="left" width={leftWidth} onResize={setLeftWidth} />

      <main className="main-content">
        <div className="terminal-container">
          <MainTabs
            state={tabs}
            terminalLabel={`Terminal (${effectivePreferredCli})`}
            onSelect={(active) => setTabs((t) => ({ ...t, active }))}
            onClose={(id) => setTabs((t) => closeTab(t, id))}
          >
            <Terminal
              key={`${workspacePath}:${effectivePreferredCli}:${terminalEpoch}`}
              workspacePath={workspacePath}
              preferredCli={effectivePreferredCli}
            />
          </MainTabs>

          <AIDriverLog />

          <footer className="ai-driver-status">
            <span role="status" className={deciding ? "loop-state deciding" : "loop-state"}>
              {deciding ? "Deciding…" : tasks.some((t) => t.status === "running") ? "Watching" : "Idle"}
            </span>
            <span title={llmHealth.map((h) => `${h.provider}: ${h.detail}`).join("\n")}>
              Local model: {formatLlmStatusLine(llmHealth)}
              {` · using ${
                effectiveLlmProvider === LLM_PROVIDER_AUTO
                  ? "oMLX, then Ollama"
                  : effectiveLlmProvider
              }`}
              {llmEnvOverrideActive ? " [env override]" : ""}
            </span>
          </footer>
        </div>
      </main>

      <PaneSplitter side="right" width={rightWidth} onResize={setRightWidth} />

      <aside className="task-panel">
        <div className="section-header">Tasks</div>
        <div className="task-list">
          {tasks.map((task) => {
            const finished = task.status === "done" || task.status === "cancelled";
            if (finished && !openTasks.has(task.id) && !task.everyPending) {
              return (
                <button
                  key={task.id}
                  type="button"
                  className={`task-row ${task.status}`}
                  aria-expanded={false}
                  onClick={() => toggleTask(task.id)}
                >
                  <span className="task-row-title">{task.title}</span>
                  <span className="task-status-badge">{task.status}</span>
                </button>
              );
            }
            return (
            <div key={task.id} className={`task-card ${task.status}`}>
              <div className="task-card-header">
                <input
                  className="task-title-input"
                  value={task.title}
                  onChange={(e) => {
                    const title = e.target.value;
                    setTasks((prev) =>
                      prev.map((t) =>
                        t.id === task.id
                          ? {
                              ...t,
                              title,
                              references: referencesFromTaskParts(title, t.notes),
                            }
                          : t
                      )
                    );
                  }}
                  disabled={task.status === "done"}
                  aria-label="Task title"
                />
                <span className={`task-status-badge${deciding && task.status === "running" ? " deciding" : ""}`}>
                  {deciding && task.status === "running" ? "deciding" : task.status}
                </span>
              </div>
              <textarea
                className="task-notes-input"
                value={task.notes ?? ""}
                placeholder="Notes. @path adds a file reference."
                onChange={(e) => {
                  const notes = e.target.value;
                  setTasks((prev) =>
                    prev.map((t) =>
                      t.id === task.id
                        ? {
                            ...t,
                            notes,
                            references: referencesFromTaskParts(t.title, notes),
                          }
                        : t
                    )
                  );
                }}
                disabled={task.status === "done" || task.status === "cancelled"}
                rows={2}
              />
              {task.references && task.references.length > 0 ? (
                <div className="task-refs" title="Saved with the task">
                  <span className="task-refs-label">references</span>
                  {task.references.map((r) => (
                    <code key={r} className="task-ref-chip">
                      {r}
                    </code>
                  ))}
                </div>
              ) : null}
              {task.everyPending ? (
                <p className="task-blocked">
                  An agent asks to repeat this every {task.everyPending}.{" "}
                  <button
                    type="button"
                    className="task-action-btn"
                    onClick={() =>
                      setTasks((prev) =>
                        prev.map((t) =>
                          t.id === task.id
                            ? {
                                ...t,
                                every: t.everyPending,
                                everyPending: undefined,
                                status: t.status === "done" ? "queued" : t.status,
                              }
                            : t
                        )
                      )
                    }
                  >
                    Confirm
                  </button>
                </p>
              ) : null}
              <div className="task-loop">
                {task.source === "mcp" ? <span title="Added by an agent over MCP">MCP</span> : null}
                <label>
                  Loop
                  <input
                    type="number"
                    min={1}
                    value={loopsLeft(task) ?? ""}
                    placeholder="∞"
                    onChange={(e) => {
                      const maxLoops = maxLoopsFor(task, Math.max(1, Math.floor(Number(e.target.value)) || 1));
                      setTasks((prev) =>
                        prev.map((t) => (t.id === task.id ? { ...t, maxLoops } : t))
                      );
                    }}
                  />
                  left <span title="Loops started">· {task.loopsUsed ?? 0} run</span>
                </label>
                <label>
                  every
                  <input
                    value={task.every ?? ""}
                    placeholder="once"
                    title="30m, 2h, 1d; empty runs once"
                    onChange={(e) => {
                      const every = e.target.value.trim() || undefined;
                      setTasks((prev) =>
                        prev.map((t) => (t.id === task.id ? { ...t, every } : t))
                      );
                    }}
                  />
                </label>
              </div>
              {task.status === "blocked" ? (
                <BlockedReason text={task.blockedReason ?? ""} />
              ) : null}
              <div className="task-card-footer">
                {finished && (
                  <button type="button" className="task-action-btn" onClick={() => toggleTask(task.id)}>
                    Collapse
                  </button>
                )}
                {task.status === "blocked" && (
                  <button
                    type="button"
                    className="task-action-btn primary"
                    onClick={() => {
                      if (!workspacePath) return;
                      void invoke("task_continue", {
                        input: { cwd: workspacePath, taskId: task.id },
                      }).catch((e) => window.alert(String(e)));
                    }}
                  >
                    Continue
                  </button>
                )}
                {(task.status === "running" || task.status === "blocked") && (
                  <button
                    type="button"
                    className="task-action-btn"
                    onClick={() => {
                      if (!workspacePath) return;
                      void invoke("task_mark_done", {
                        input: { cwd: workspacePath, taskId: task.id },
                      }).catch((e) => console.error("task_mark_done failed:", e));
                    }}
                  >
                    Done
                  </button>
                )}
                {(task.status === "queued" || task.status === "running" || task.status === "blocked") && (
                  <button
                    type="button"
                    className="task-action-btn"
                    onClick={() => {
                      if (!workspacePath) return;
                      void invoke("task_mark_cancelled", {
                        input: { cwd: workspacePath, taskId: task.id },
                      }).catch((e) =>
                        console.error("task_mark_cancelled failed:", e)
                      );
                    }}
                  >
                    Cancel
                  </button>
                )}
                {task.status === "cancelled" && (
                  <>
                    <button
                      type="button"
                      className="task-action-btn"
                      onClick={() =>
                        setTasks((prev) =>
                          prev.map((t) =>
                            t.id === task.id ? { ...t, status: "queued" as const } : t
                          )
                        )
                      }
                    >
                      Retry
                    </button>
                    <button
                      type="button"
                      className="task-action-btn"
                      onClick={() =>
                        setTasks((prev) => prev.filter((t) => t.id !== task.id))
                      }
                    >
                      Delete
                    </button>
                  </>
                )}
              </div>
            </div>
            );
          })}
        </div>
        <TaskComposer
          workspacePath={workspacePath}
          activeFilePath={activeFilePath}
          draft={newTaskDraft}
          onDraftChange={setNewTaskDraft}
          onEnqueue={() => {
            const { title, notes } = parseNewTaskDraft(newTaskDraft);
            const references = extractAtReferences(newTaskDraft.trim());
            setTasks((prev) => [
              ...prev,
              {
                id: crypto.randomUUID(),
                title,
                ...(notes ? { notes } : {}),
                ...(references.length > 0 ? { references } : {}),
                status: "queued",
                enqueuedAt: new Date().toISOString(),
              },
            ]);
            setNewTaskDraft("");
          }}
        />
      </aside>
    </div>
  );
}

export default App;
