import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { toWorkspaceRelativePath } from "../lib/workspaceRelativePath";
import { porcelainPath } from "../lib/mainTabs";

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
  onOpenGlobalSettings: () => void;
  /** RFC 0011：资源管理器中选中文件时回调（工作区相对 POSIX 路径） */
  onActiveFileChange?: (relativePath: string | null) => void;
  /** RFC 0016 */
  onOpenDiff: (relativePath: string) => void;
}

// Extension → color mapping
const EXT_COLOR: Record<string, string> = {
  ts: "#3b82f6", tsx: "#61dafb", js: "#fbbf24", jsx: "#f0db4f",
  rs: "#f97316", toml: "#f59e0b", json: "#94a3b8", css: "#a78bfa",
  md: "#64748b", html: "#f87171", svg: "#22c55e",
  png: "#ec4899", jpg: "#ec4899", gif: "#ec4899",
  lock: "#475569", sh: "#22c55e", yaml: "#f59e0b", yml: "#f59e0b",
};

function extColor(name: string): string {
  const ext = name.split(".").pop()?.toLowerCase() ?? "";
  return EXT_COLOR[ext] ?? "#64748b";
}

// ------- SVG Icons -------
const IconFolder = () => (
  <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
    <path d="M1 4a1 1 0 011-1h4.586A1 1 0 017.293 3.293L8 4h6a1 1 0 011 1v7a1 1 0 01-1 1H2a1 1 0 01-1-1V4z" />
  </svg>
);
const IconFolderOpen = () => (
  <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
    <path d="M1 4a1 1 0 011-1h4.586A1 1 0 017.293 3.293L8 4h6a1 1 0 011 1v1H1V4z" opacity="0.9" />
    <path d="M1 7h14l-1.5 6H2.5L1 7z" opacity="0.75" />
  </svg>
);
const IconFile = ({ name }: { name: string }) => (
  <svg width="13" height="13" viewBox="0 0 16 16" fill={extColor(name)}>
    <path d="M4 1h6.414L13 3.586V14a1 1 0 01-1 1H4a1 1 0 01-1-1V2a1 1 0 011-1z" opacity="0.85" />
    <path d="M10 1l3 3h-2.5A.5.5 0 0110 3.5V1z" fill="white" opacity="0.25" />
  </svg>
);
const IconChevron = ({ open }: { open: boolean }) => (
  <svg
    width="10" height="10" viewBox="0 0 10 10" fill="currentColor"
    style={{ transform: open ? "rotate(90deg)" : "rotate(0deg)", transition: "transform 0.15s ease" }}
  >
    <path d="M3 2l4 3-4 3V2z" />
  </svg>
);
const IconRefresh = () => (
  <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor">
    <path d="M14 8A6 6 0 112.022 9H4a4 4 0 107.938-2H14V3l-3 3 3 3V6z" />
  </svg>
);

// ------- Recursive file tree node -------
function TreeNode({
  item,
  depth,
  workspaceRoot,
  onActiveFileChange,
}: {
  item: FileInfo;
  depth: number;
  workspaceRoot: string;
  onActiveFileChange?: (relativePath: string | null) => void;
}) {
  const [children, setChildren] = useState<FileInfo[] | null>(null);
  const [expanded, setExpanded] = useState(false);
  const [loading, setLoading] = useState(false);

  const handleRowClick = async (e: React.MouseEvent) => {
    e.stopPropagation();
    if (!item.isDir) {
      const rel = toWorkspaceRelativePath(workspaceRoot, item.path);
      onActiveFileChange?.(rel);
      return;
    }
    if (!expanded && children === null) {
      setLoading(true);
      try {
        const result = await invoke<FileInfo[]>("list_files", { cwd: item.path });
        setChildren(result);
      } catch {
        void 0;
      }
      setLoading(false);
    }
    setExpanded((v) => !v);
  };

  return (
    <div>
      <div
        className={`tree-row ${item.isDir ? "tree-dir" : "tree-file"}`}
        style={{ paddingLeft: `${depth * 14 + 4}px` }}
        onClick={handleRowClick}
        title={item.path}
      >
        {/* indent guides */}
        {Array.from({ length: depth }).map((_, i) => (
          <span key={i} className="tree-guide" style={{ left: `${i * 14 + 11}px` }} />
        ))}

        {/* chevron — hidden for files */}
        <span className={`tree-chevron ${item.isDir ? "" : "tree-chevron-invis"}`}>
          {loading ? <span style={{ fontSize: 9 }}>·</span> : <IconChevron open={expanded} />}
        </span>

        {/* icon */}
        <span className="tree-icon" style={{ color: item.isDir ? "#fbbf24" : undefined }}>
          {item.isDir
            ? expanded ? <IconFolderOpen /> : <IconFolder />
            : <IconFile name={item.name} />}
        </span>

        {/* label */}
        <span className={`tree-label ${item.isDir ? "tree-label-dir" : ""}`}>{item.name}</span>
      </div>

      {expanded && children !== null && (
        <div>
          {children.length === 0
            ? <div className="tree-empty" style={{ paddingLeft: `${(depth + 1) * 14 + 4}px` }}>empty</div>
            : children.map((c) => (
                <TreeNode
                  key={c.path}
                  item={c}
                  depth={depth + 1}
                  workspaceRoot={workspaceRoot}
                  onActiveFileChange={onActiveFileChange}
                />
              ))}
        </div>
      )}
    </div>
  );
}

// ------- Sidebar -------
export function Sidebar({
  workspacePath,
  effectivePreferredCli,
  effectiveLlmProvider,
  cliEnvOverrideActive,
  llmEnvOverrideActive,
  onOpenSettings,
  onOpenGlobalSettings,
  onActiveFileChange,
  onOpenDiff,
}: SidebarProps) {
  const [files, setFiles] = useState<FileInfo[]>([]);
  const [git, setGit] = useState<GitStatus | null>(null);
  const [loading, setLoading] = useState(false);

  const refreshFiles = useCallback(async () => {
    setLoading(true);
    try {
      const r = await invoke<FileInfo[]>("list_files", { cwd: workspacePath });
      setFiles(r);
    } catch {
      void 0;
    }
    setLoading(false);
  }, [workspacePath]);

  const refreshGit = useCallback(async () => {
    try {
      const r = await invoke<GitStatus>("get_git_status", { cwd: workspacePath });
      setGit(r);
    } catch {
      void 0;
    }
  }, [workspacePath]);

  useEffect(() => {
    if (!workspacePath) return;
    void (async () => {
      await refreshFiles();
      await refreshGit();
    })();
    const t = setInterval(() => {
      void refreshGit();
    }, 10000);
    return () => clearInterval(t);
  }, [workspacePath, refreshFiles, refreshGit]);

  const basename = workspacePath.split(/[/\\]/).pop() || workspacePath;

  return (
    <aside className="sidebar">
      {/* ── Workspace header ── */}
      <div className="sb-workspace">
        <div className="sb-ws-title">
          <span className="sb-ws-dot" />
          <span className="sb-ws-name">{basename}</span>
          <button className="sb-icon-btn" onClick={refreshFiles} title="Refresh files">
            <IconRefresh />
          </button>
        </div>
        <div className="sb-ws-path" title={workspacePath}>{workspacePath}</div>
      </div>

      {/* ── Explorer ── */}
      <div className="sb-section sb-explorer">
        <div className="sb-section-label">
          <span className="sb-section-title">EXPLORER</span>
        </div>
        <div className="sb-tree-wrap">
          {loading
            ? <div className="sb-loading">Loading...</div>
            : files.map((f) => (
                <TreeNode
                  key={f.path}
                  item={f}
                  depth={0}
                  workspaceRoot={workspacePath}
                  onActiveFileChange={onActiveFileChange}
                />
              ))
          }
        </div>
      </div>

      {/* ── Git ── */}
      {git && (
        <div className="sb-section sb-git">
          <div className="sb-section-label">
            <span className="sb-section-title">SOURCE CONTROL</span>
            <span className="sb-branch">⎇ {git.branch}</span>
          </div>
          <div className="sb-git-list">
            {git.modified.length > 0 ? (
              git.modified.slice(0, 12).map((m, i) => {
                const letter = m[0]?.toLowerCase() ?? "?";
                return (
                  <button
                    type="button"
                    key={i}
                    className="sb-git-item"
                    onClick={() => onOpenDiff(porcelainPath(m))}
                  >
                    <span className={`sb-git-badge sb-git-${letter}`}>{m.substring(0, 2).trim()}</span>
                    <span className="sb-git-path">{m.substring(3)}</span>
                  </button>
                );
              })
            ) : (
              <div className="sb-git-clean">✓ No changes</div>
            )}
          </div>
        </div>
      )}

      {/* ── Footer settings ── */}
      <div className="sb-footer">
        <div className="sb-footer-actions">
          <button
            type="button"
            className="sb-global-btn"
            title="在应用内编辑 ~/.xuanwu/settings.toml 中的 LLM 端点"
            onClick={onOpenGlobalSettings}
          >
            全局配置
          </button>
          <button type="button" className="sb-settings-btn" onClick={onOpenSettings}>
            <svg width="13" height="13" viewBox="0 0 16 16" fill="currentColor">
              <path d="M8 5a3 3 0 100 6A3 3 0 008 5zm0 1.5a1.5 1.5 0 110 3 1.5 1.5 0 010-3z"/>
              <path d="M8 1a7 7 0 100 14A7 7 0 008 1zM2.12 8a5.88 5.88 0 0111.76 0 5.88 5.88 0 01-11.76 0z" opacity="0.5"/>
            </svg>
            工作区
          </button>
        </div>
        <div className="sb-env-row">
          <span className="sb-env-key">CLI</span>
          <code className="sb-env-val">{effectivePreferredCli}</code>
          {cliEnvOverrideActive && <span className="sb-env-badge">ENV</span>}
        </div>
        <div className="sb-env-row">
          <span className="sb-env-key">LLM</span>
          <code className="sb-env-val sb-env-llm">{effectiveLlmProvider}</code>
          {llmEnvOverrideActive && <span className="sb-env-badge">ENV</span>}
        </div>
      </div>
    </aside>
  );
}
