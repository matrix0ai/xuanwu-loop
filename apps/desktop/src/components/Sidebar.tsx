import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";

interface FileInfo {
  name: string;
  isDir: boolean;
  path: string;
}

interface GitStatus {
  branch: string;
  modified: string[];
}

interface SidebarProps {
  workspacePath: string;
  effectivePreferredCli: string;
  effectiveLlmProvider: string;
  cliEnvOverrideActive: boolean;
  llmEnvOverrideActive: boolean;
  onOpenSettings: () => void;
}

export function Sidebar({ 
  workspacePath, 
  effectivePreferredCli, 
  effectiveLlmProvider, 
  cliEnvOverrideActive, 
  llmEnvOverrideActive, 
  onOpenSettings 
}: SidebarProps) {
  const [files, setFiles] = useState<FileInfo[]>([]);
  const [git, setGit] = useState<GitStatus | null>(null);
  const [loading, setLoading] = useState(false);

  const refreshFiles = async () => {
    try {
      const result = await invoke<FileInfo[]>("list_files", { cwd: workspacePath });
      setFiles(result);
    } catch (e) {
      console.error("Failed to list files:", e);
    }
  };

  const refreshGit = async () => {
    try {
      const result = await invoke<GitStatus>("get_git_status", { cwd: workspacePath });
      setGit(result);
    } catch (e) {
      console.error("Failed to get git status:", e);
    }
  };

  useEffect(() => {
    setLoading(true);
    const loadAll = async () => {
      await Promise.all([refreshFiles(), refreshGit()]);
      setLoading(false);
    };
    loadAll();

    // Auto refresh git every 10s
    const timer = setInterval(refreshGit, 10000);
    return () => clearInterval(timer);
  }, [workspacePath]);

  const basename = workspacePath.split(/[\\/]/).pop() || workspacePath;

  return (
    <aside className="sidebar">
      {/* Top: Workspace Info */}
      <div className="sidebar-section workspace-info">
        <div className="section-header">
          <span className="icon">📁</span>
          <h3>{basename}</h3>
        </div>
        <div className="path-display" title={workspacePath}>
          {workspacePath}
        </div>
      </div>

      {/* Middle: File Tree */}
      <div className="sidebar-section file-explorer">
        <div className="section-header">
          <span>文件列表</span>
          <button className="refresh-btn" onClick={refreshFiles} title="刷新文件">
            ↻
          </button>
        </div>
        <div className="file-list">
          {loading ? (
            <div className="sidebar-loading">正在读取目录...</div>
          ) : (
            files.map((f) => (
              <div key={f.path} className={`file-item ${f.isDir ? "directory" : "file"}`}>
                <span className="file-icon">{f.isDir ? "📂" : "📄"}</span>
                <span className="file-name">{f.name}</span>
              </div>
            ))
          )}
        </div>
      </div>

      {/* Bottom: Git Status */}
      <div className="sidebar-section git-status">
        <div className="section-header">
          <span>Git 状态</span>
          {git && <span className="branch-tag">{git.branch}</span>}
        </div>
        <div className="git-changes">
          {git && git.modified.length > 0 ? (
            git.modified.map((m, i) => (
              <div key={i} className="git-item">
                <span className="change-tag">{m.substring(0, 2)}</span>
                <span className="change-path">{m.substring(3)}</span>
              </div>
            ))
          ) : (
            <div className="git-clean">无未提交更改</div>
          )}
        </div>
      </div>

      <div className="sidebar-settings">
        <div className="setting-badge-group">
          <p className="path-label">终端 CLI</p>
          <code className="path-value preferred-cli-badge">{effectivePreferredCli}</code>
          {cliEnvOverrideActive && <span className="env-override-chip">ENV</span>}
        </div>
        <div className="setting-badge-group">
          <p className="path-label">LLM 后端</p>
          <code className="path-value llm-provider-badge">{effectiveLlmProvider}</code>
          {llmEnvOverrideActive && <span className="env-override-chip">ENV</span>}
        </div>
        <button type="button" className="settings-open-btn" onClick={onOpenSettings}>
          打开设置…
        </button>
      </div>
    </aside>
  );
}
