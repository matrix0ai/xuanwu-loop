import { useState, useEffect } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { Terminal } from "./components/Terminal";
import { Sidebar } from "./components/Sidebar";
import { AIDriverLog } from "./components/AIDriverLog";
import { WorkspaceSettingsPanel } from "./components/WorkspaceSettingsPanel";
import { WorkspaceOnboardingSelection } from "./components/WorkspaceOnboardingSelection";
import { PREFERRED_CLI_AUTO, PreferredCliValue } from "./lib/preferredCli";
import { LLM_PROVIDER_AUTO, LlmProviderValue } from "./lib/llmProviders";
import {
  formatLlmStatusLine,
  type LlmHealthEntry,
} from "./lib/aiDriverHealth";
import type { GlobalSettings } from "./lib/globalSettings";
import { CMD_OPEN_GLOBAL_XUANWU_SETTINGS } from "./lib/tauriCommands";

import "./App.css";

interface Task {
  id: string;
  title: string;
  status: "running" | "queued" | "cancelled" | "done";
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
  const [onboardingError, setOnboardingError] = useState<string | null>(null);
  const [tasks, setTasks] = useState<Task[]>([]);
  const [isInitializing, setIsInitializing] = useState(true);
  const [llmHealth, setLlmHealth] = useState<LlmHealthEntry[]>([]);

  useEffect(() => {
    const initGlobal = async () => {
      try {
        const global = await invoke<GlobalSettings>("get_global_settings");
        if (global.lastWorkspace) {
          const snap = await refreshWorkspaceSettings(global.lastWorkspace);
          if (snap.settingsExists) {
            await openWorkspacePath(global.lastWorkspace);
          }
        }
      } catch (e) {
        console.error("Failed to load global settings", e);
      } finally {
        setIsInitializing(false);
      }
    };
    initGlobal();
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
      console.error("加载工作区设置失败:", e);
      const defaultSnap = {
        preferredCli: PREFERRED_CLI_AUTO,
        llmProvider: LLM_PROVIDER_AUTO,
        effectivePreferredCli: PREFERRED_CLI_AUTO,
        effectiveLlmProvider: LLM_PROVIDER_AUTO,
        cliEnvOverrideActive: false,
        llmEnvOverrideActive: false,
        settingsExists: false,
      };
      applySettingsSnapshot(defaultSnap as any);
      return defaultSnap;
    }
  };

  const loadWorkspaceData = async (path: string) => {
    try {
      const tasksJson = await invoke<string>("get_workspace_data", { cwd: path });
      const loadedTasks = JSON.parse(tasksJson);
      setTasks(loadedTasks);
    } catch (e) {
      console.error("加载工作区数据失败:", e);
      setTasks([]);
    }
  };

  const openWorkspacePath = async (path: string) => {
    await refreshWorkspaceSettings(path);
    await loadWorkspaceData(path);
    setWorkspacePath(path);
    setTerminalEpoch(0);
    try {
      await invoke("save_global_settings", { lastWorkspace: path } satisfies GlobalSettings);
    } catch (e) {
      console.error("Failed to save global settings", e);
    }
  };

  // Persistent Cache Sync (RFC 0004)
  useEffect(() => {
    if (workspacePath && tasks.length > 0) {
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
      syncData();
    }
  }, [tasks, workspacePath]);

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
        console.error("ai_driver_llm_health 失败:", e);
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

  const handleOpenFolder = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Open Workspace Folder",
      });
      if (selected) {
        const path = selected as string;
        // Check if settings already exist
        const snap = await refreshWorkspaceSettings(path);
        if (snap.settingsExists) {
          await openWorkspacePath(path);
        } else {
          setPendingWorkspacePath(path);
          setOnboardingError(null);
        }
      }
    } catch (e) {
      console.error("Failed to open dialog:", e);
    }
  };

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
      setOnboardingError(`无法初始化工作区: ${errMessage}`);
      console.error("Failed to initialize workspace settings:", e);
    }
  };

  const handleSettingsSaved = () => {
    if (!workspacePath) return;
    void refreshWorkspaceSettings(workspacePath).then(() => {
      setTerminalEpoch((n) => n + 1);
    });
  };

  if (pendingWorkspacePath) {
    return (
      <WorkspaceOnboardingSelection 
        path={pendingWorkspacePath} 
        onConfirm={handleOnboardingConfirm}
        onCancel={() => setPendingWorkspacePath(null)}
        error={onboardingError}
      />
    );
  }

  if (isInitializing) {
    return <div className="onboarding-center"><p>Loading Xuanwu Environment...</p></div>;
  }

  if (!workspacePath) {
    return (
      <div className="onboarding-center">
        <div className="onboarding-bg-glow"></div>
        <div className="onboarding-card">
          <h1>xuanwu (玄武)</h1>
          <p>
            Welcome to the AI-driven Terminal workspace. 
            To begin, select a project folder. Settings will automatically sync to global <code>~/.xuanwu/settings.toml</code>.
          </p>
          <button className="open-btn" onClick={handleOpenFolder}>
            <span>Initialize Workspace</span>
            <div className="btn-glow"></div>
          </button>
          <button
            type="button"
            className="onboarding-global-link"
            onClick={() => {
              void invoke(CMD_OPEN_GLOBAL_XUANWU_SETTINGS).catch((err) =>
                console.error("打开全局 xuanwu 设置失败:", err)
              );
            }}
          >
            打开全局 settings.toml（oMLX / Ollama 等）
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="layout-container">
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
      />

      <main className="main-content">
        <div className="terminal-container">
          <header className="middle-header">
            <span>Terminal ({effectivePreferredCli})</span>
            <div className="session-tag">xuanwu-main-001</div>
          </header>

          <section className="terminal-view">
            <Terminal
              key={`${workspacePath}:${effectivePreferredCli}:${terminalEpoch}`}
              workspacePath={workspacePath}
              preferredCli={effectivePreferredCli}
            />
          </section>

          <section className="ai-log-viewport">
            <header className="sub-header">AI Driver (Reasoning Stream)</header>
            <div className="ai-log-inner">
              <AIDriverLog />
            </div>
          </section>

          <footer className="ai-driver-status">
            <span>AI Driver: Active</span>
            <span title={llmHealth.map((h) => `${h.provider}: ${h.detail}`).join("\n")}>
              本地 LLM: {formatLlmStatusLine(llmHealth)}
              {` · 策略: ${
                effectiveLlmProvider === LLM_PROVIDER_AUTO
                  ? "自动（oMLX → Ollama）"
                  : effectiveLlmProvider
              }`}
              {llmEnvOverrideActive ? " [ENV 覆盖]" : ""}
            </span>
          </footer>
        </div>
      </main>

      <aside className="task-panel">
        <div className="section-header">Tasks</div>
        <div className="task-list">
          {tasks.map((task) => (
            <div key={task.id} className={`task-card ${task.status}`}>
              <div className="task-card-header">
                <span className="task-title">{task.title}</span>
                <span className="task-status-badge">{task.status}</span>
              </div>
              <div className="task-card-footer">
                {task.status !== "done" && (
                  <button type="button" className="task-action-btn">
                    {task.status === "cancelled" ? "Retry" : "Cancel"}
                  </button>
                )}
                {task.status === "cancelled" && (
                  <button type="button" className="task-action-btn">
                    Delete
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
        <div className="rich-input-container">
          <textarea className="rich-input" placeholder="Ask anything about this project..." />
          <div className="input-toolbar">
            <button
              type="button"
              onClick={() =>
                setTasks((prev) => [
                  ...prev,
                  {
                    id: crypto.randomUUID(),
                    title: "New task",
                    status: "queued",
                  },
                ])
              }
            >
              Add Task
            </button>
            <button type="button" className="primary">
              Execute
            </button>
          </div>
        </div>
      </aside>
    </div>
  );
}

export default App;
