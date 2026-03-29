import { useState, useEffect } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { Terminal } from "./components/Terminal";
import { AIDriverLog } from "./components/AIDriverLog";
import { WorkspaceSettingsPanel } from "./components/WorkspaceSettingsPanel";
import { PREFERRED_CLI_AUTO } from "./lib/preferredCli";
import { XUANWU_PREFERRED_CLI_ENV } from "./lib/xuanwuEnv";
import "./App.css";

interface Task {
  id: string;
  title: string;
  status: "running" | "queued" | "cancelled" | "done";
}

interface WorkspaceSettingsSnapshot {
  preferredCli: string;
  effectivePreferredCli: string;
  cliEnvOverrideActive: boolean;
}

function App() {
  const [workspacePath, setWorkspacePath] = useState<string | null>(null);
  const [preferredCliFromFile, setPreferredCliFromFile] = useState<string>(PREFERRED_CLI_AUTO);
  const [effectivePreferredCli, setEffectivePreferredCli] = useState<string>(PREFERRED_CLI_AUTO);
  const [cliEnvOverrideActive, setCliEnvOverrideActive] = useState(false);
  const [terminalEpoch, setTerminalEpoch] = useState(0);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [tasks, setTasks] = useState<Task[]>([
    { id: "1", title: "Open Workspace", status: "done" },
    { id: "2", title: "AI CLI Driver", status: "running" },
    { id: "3", title: "CLI Pattern Match", status: "queued" },
  ]);

  const applySettingsSnapshot = (s: WorkspaceSettingsSnapshot) => {
    setPreferredCliFromFile(s.preferredCli || PREFERRED_CLI_AUTO);
    setEffectivePreferredCli(s.effectivePreferredCli || PREFERRED_CLI_AUTO);
    setCliEnvOverrideActive(Boolean(s.cliEnvOverrideActive));
  };

  const refreshWorkspaceSettings = async (path: string) => {
    try {
      const snap = await invoke<WorkspaceSettingsSnapshot>("get_workspace_settings", { cwd: path });
      applySettingsSnapshot(snap);
    } catch (e) {
      console.error("加载工作区设置失败:", e);
      applySettingsSnapshot({
        preferredCli: PREFERRED_CLI_AUTO,
        effectivePreferredCli: PREFERRED_CLI_AUTO,
        cliEnvOverrideActive: false,
      });
    }
  };

  const openWorkspacePath = async (path: string) => {
    await refreshWorkspaceSettings(path);
    setWorkspacePath(path);
    setTerminalEpoch(0);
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

  const handleOpenFolder = async () => {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: "Open Workspace Folder",
      });
      if (selected) {
        await openWorkspacePath(selected as string);
      }
    } catch (e) {
      console.error("Failed to open dialog:", e);
    }
  };

  const handleSettingsSaved = () => {
    if (!workspacePath) return;
    void refreshWorkspaceSettings(workspacePath).then(() => {
      setTerminalEpoch((n) => n + 1);
    });
  };

  if (!workspacePath) {
    return (
      <div className="onboarding-center">
        <div className="onboarding-card">
          <h1>xuanwu (玄武)</h1>
          <p>
            Welcome to the AI-driven Terminal. To begin, select a project folder. Terminal CLI order is
            configurable in settings (.xuanwu/settings.toml), with optional override via{" "}
            {XUANWU_PREFERRED_CLI_ENV}.
          </p>
          <button className="open-btn" onClick={handleOpenFolder}>
            Open Workspace Folder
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
          cliEnvOverrideActive={cliEnvOverrideActive}
          effectivePreferredCli={effectivePreferredCli}
          onSettingsSaved={handleSettingsSaved}
          onClose={() => setSettingsOpen(false)}
        />
      ) : null}

      <aside className="sidebar">
        <div className="section-header">Project</div>
        <div className="file-info">
          <p className="path-label">Workspace:</p>
          <code className="path-value">{workspacePath}</code>
        </div>
        <div className="persistence-indicator">
          <span>Cache: .xuanwu (active)</span>
        </div>
        <div className="sidebar-settings">
          <p className="path-label">终端 CLI（生效）</p>
          <code className="path-value preferred-cli-badge">{effectivePreferredCli}</code>
          {cliEnvOverrideActive ? (
            <span className="env-override-chip">
              ENV {XUANWU_PREFERRED_CLI_ENV}
            </span>
          ) : (
            <span className="settings-file-hint">来自 settings.toml</span>
          )}
          <button type="button" className="settings-open-btn" onClick={() => setSettingsOpen(true)}>
            打开设置…
          </button>
        </div>
      </aside>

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
            <span>Local LLM: Ollama (Connected)</span>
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
