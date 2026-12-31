import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getAtCompletionContext } from "../lib/taskComposerAt";

interface TaskComposerProps {
  workspacePath: string;
  /** 侧边栏选中的文件（工作区相对 POSIX 路径） */
  activeFilePath: string | null;
  draft: string;
  onDraftChange: (v: string) => void;
  /** 解析草稿并入队（首行 title，其余 notes） */
  onEnqueue: () => void;
}

/**
 * RFC 0011：多行任务草稿、Shift+Enter 提交、`@` 路径补全。
 * 未使用第三方 Mention 组件：原生 `<textarea>` + 覆盖列表，避免依赖与包体膨胀。
 */
export function TaskComposer({
  workspacePath,
  activeFilePath,
  draft,
  onDraftChange,
  onEnqueue,
}: TaskComposerProps) {
  const taRef = useRef<HTMLTextAreaElement>(null);
  const [paths, setPaths] = useState<string[]>([]);
  const [pathsLoading, setPathsLoading] = useState(true);
  const [pathsError, setPathsError] = useState(false);
  const [atOpen, setAtOpen] = useState(false);
  const [atFilter, setAtFilter] = useState("");
  const [atFrom, setAtFrom] = useState(0);
  const [highlight, setHighlight] = useState(0);

  useEffect(() => {
    let cancelled = false;
    setPathsLoading(true);
    setPathsError(false);
    void (async () => {
      try {
        const list = await invoke<string[]>("list_workspace_paths_for_picker", {
          cwd: workspacePath,
        });
        if (!cancelled) {
          setPaths(list);
          setPathsError(false);
        }
      } catch {
        if (!cancelled) {
          setPaths([]);
          setPathsError(true);
        }
      } finally {
        if (!cancelled) setPathsLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [workspacePath]);

  const filtered = atFilter
    ? paths.filter((p) => p.toLowerCase().includes(atFilter.toLowerCase())).slice(0, 40)
    : paths.slice(0, 40);

  const syncAtState = useCallback(() => {
    const el = taRef.current;
    if (!el) return;
    const ctx = getAtCompletionContext(el.value, el.selectionStart);
    if (ctx) {
      setAtOpen(true);
      setAtFrom(ctx.from);
      setAtFilter(ctx.query);
      setHighlight(0);
    } else {
      setAtOpen(false);
    }
  }, []);

  const insertCurrentFile = () => {
    if (!activeFilePath) return;
    const el = taRef.current;
    const path = activeFilePath;
    const insert = `@${path} `;
    if (!el) {
      onDraftChange(draft + insert);
      return;
    }
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const next = draft.slice(0, start) + insert + draft.slice(end);
    onDraftChange(next);
    requestAnimationFrame(() => {
      const pos = start + insert.length;
      el.focus();
      el.setSelectionRange(pos, pos);
    });
  };

  const pickPath = (path: string) => {
    const el = taRef.current;
    if (!el) return;
    const before = draft.slice(0, atFrom);
    const after = draft.slice(el.selectionStart);
    const inserted = `@${path} `;
    const next = before + inserted + after;
    onDraftChange(next);
    setAtOpen(false);
    requestAnimationFrame(() => {
      const pos = before.length + inserted.length;
      el.focus();
      el.setSelectionRange(pos, pos);
    });
  };

  const handleKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if (atOpen && (e.key === "ArrowDown" || e.key === "ArrowUp")) {
      e.preventDefault();
      const n = filtered.length;
      if (n === 0) return;
      setHighlight((h) => {
        if (e.key === "ArrowDown") return (h + 1) % n;
        return (h - 1 + n) % n;
      });
      return;
    }
    if (atOpen && e.key === "Enter" && !e.shiftKey) {
      if (filtered.length > 0) {
        e.preventDefault();
        if (filtered[highlight]) pickPath(filtered[highlight]);
      }
      return;
    }
    if (atOpen && e.key === "Escape") {
      e.preventDefault();
      setAtOpen(false);
      return;
    }
    if (e.key === "Enter" && e.shiftKey) {
      e.preventDefault();
      onEnqueue();
    }
  };

  return (
    <div className="rich-input-container">
      <div className="task-composer-wrap">
        <textarea
          ref={taRef}
          className="rich-input"
          id="task-composer-draft"
          aria-label="新任务草稿：首行为标题，其余为备注。Shift+Enter 加入队列并自动运行（空闲时）。"
          aria-describedby="task-composer-hint"
          placeholder="首行标题，其余为备注。输入 @ 可补全文件路径。Shift+Enter 提交。"
          value={draft}
          onChange={(e) => {
            onDraftChange(e.target.value);
            requestAnimationFrame(syncAtState);
          }}
          onInput={syncAtState}
          onKeyUp={syncAtState}
          onClick={syncAtState}
          onCompositionEnd={syncAtState}
          onKeyDown={handleKeyDown}
          rows={5}
        />
        {atOpen ? (
          <ul className="at-picker" role="listbox" aria-busy={pathsLoading}>
            {pathsLoading ? (
              <li className="at-picker-item at-picker-muted">正在加载工作区路径…</li>
            ) : pathsError ? (
              <li className="at-picker-item at-picker-muted">无法加载路径列表（请检查工作区权限）</li>
            ) : filtered.length === 0 ? (
              <li className="at-picker-item at-picker-muted">
                {atFilter ? "无匹配路径" : paths.length === 0 ? "工作区内无可用文件路径" : "无匹配路径"}
              </li>
            ) : (
              filtered.map((p, i) => (
                <li
                  key={p}
                  role="option"
                  aria-selected={i === highlight}
                  className={`at-picker-item ${i === highlight ? "at-picker-active" : ""}`}
                  onMouseDown={(ev) => {
                    ev.preventDefault();
                    pickPath(p);
                  }}
                >
                  {p}
                </li>
              ))
            )}
          </ul>
        ) : null}
      </div>
      <p id="task-composer-hint" className="task-composer-hint">
        Shift+Enter 加入队列；空闲时保存后会自动 refine + 注入。当前文件：
        {activeFilePath ? (
          <code className="task-composer-file">{activeFilePath}</code>
        ) : (
          <span className="task-composer-muted">（在资源管理器点击文件）</span>
        )}
      </p>
      <div className="input-toolbar">
        <button type="button" onClick={insertCurrentFile} disabled={!activeFilePath}>
          @当前文件
        </button>
        <button type="button" onClick={onEnqueue}>
          Add Task
        </button>
        <button
          type="button"
          className="secondary"
          title="通常保存后会自动跑队列；仅在未触发时手动重试"
          onClick={() => {
            void invoke("try_run_task_queue", { cwd: workspacePath });
          }}
        >
          Retry queue
        </button>
      </div>
    </div>
  );
}
