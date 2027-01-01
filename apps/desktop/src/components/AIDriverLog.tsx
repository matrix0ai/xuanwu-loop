import { useState, useEffect, useRef } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { invoke } from "@tauri-apps/api/core";

interface LogMessage {
  thought: string;
  action: string;
  backend?: string;
  autoReplied?: boolean;
  /** RFC 0009 任务队列遥测 */
  taskId?: string;
  phase?: string;
  at?: number;
}

const HEIGHT_KEY = "xuanwu.log.height";
const COLLAPSED_KEY = "xuanwu.log.collapsed";
const MIN_HEIGHT = 80;

/** Keeps at least this much of the window for the terminal. */
const clampHeight = (h: number) => Math.round(Math.max(MIN_HEIGHT, Math.min(window.innerHeight - 200, h)));

/** RFC 0016: the decision log under the main area. */
export function AIDriverLog() {
  const [logs, setLogs] = useState<LogMessage[]>([]);
  const [height, setHeight] = useState(() => Number(localStorage.getItem(HEIGHT_KEY)) || 220);
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(COLLAPSED_KEY) === "true");
  const body = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const panel = useRef<HTMLElement>(null);

  useEffect(() => {
    void invoke<LogMessage[]>("get_ai_driver_state")
      .then((rows) => {
        if (rows?.length) setLogs(rows);
      })
      .catch(() => {
        void 0;
      });

    const unlisten = getCurrentWebviewWindow().listen<LogMessage>("ai_driver_msg", (event) => {
      setLogs((prev) => [...prev, event.payload]);
    });

    return () => {
      unlisten.then((u) => u());
    };
  }, []);

  useEffect(() => {
    if (following.current && body.current) body.current.scrollTop = body.current.scrollHeight;
  }, [logs, collapsed]);

  const resize = (next: number) => {
    const clamped = clampHeight(next);
    localStorage.setItem(HEIGHT_KEY, String(clamped));
    setHeight(clamped);
  };

  const toggle = () => {
    localStorage.setItem(COLLAPSED_KEY, String(!collapsed));
    setCollapsed(!collapsed);
  };

  return (
    <section ref={panel} className="ai-log-viewport" style={collapsed ? undefined : { height }}>
      {collapsed ? null : (
        <div
          className="log-splitter"
          role="separator"
          aria-orientation="horizontal"
          aria-label="Resize decision log"
          aria-valuenow={height}
          aria-valuemin={MIN_HEIGHT}
          tabIndex={0}
          onPointerDown={(e) => {
            e.preventDefault();
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerMove={(e) => {
            if (!e.currentTarget.hasPointerCapture(e.pointerId) || !panel.current) return;
            resize(panel.current.getBoundingClientRect().bottom - e.clientY);
          }}
          onKeyDown={(e) => {
            if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
            e.preventDefault();
            resize(height + (e.key === "ArrowUp" ? 24 : -24));
          }}
        />
      )}
      <button type="button" className="log-header" aria-expanded={!collapsed} onClick={toggle}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true" className={collapsed ? "" : "open"}>
          <path d="M3 2l4 3-4 3V2z" fill="currentColor" />
        </svg>
        Decision log
        <span className="log-count">{logs.length}</span>
      </button>
      {collapsed ? null : (
        <div
          ref={body}
          className="ai-log-stream"
          onScroll={(e) => {
            const el = e.currentTarget;
            following.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
          }}
        >
          {logs.length === 0 ? (
            <p className="empty-log">No decisions yet. Add a task and each step Xuanwu takes is listed here.</p>
          ) : (
            logs.map((log, index) => (
              <div key={index} className="log-entry">
                {log.at ? (
                  <time className="log-time" dateTime={new Date(log.at).toISOString()}>
                    {new Date(log.at).toLocaleTimeString([], { hour12: false })}
                  </time>
                ) : null}
                <span className="log-action">{log.action}</span>
                {log.taskId ? <span className="log-backend"> task {log.taskId.slice(0, 8)}</span> : null}
                {log.backend ? <span className="log-backend"> {log.backend}</span> : null}
                {log.autoReplied ? <span className="log-auto"> auto-replied y</span> : null}
                <span className="log-thought">{log.thought}</span>
              </div>
            ))
          )}
        </div>
      )}
    </section>
  );
}
