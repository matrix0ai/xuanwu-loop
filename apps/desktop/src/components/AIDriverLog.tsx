import { useState, useEffect } from "react";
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
}

export function AIDriverLog() {
  const [logs, setLogs] = useState<LogMessage[]>([]);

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

  return (
    <div className="ai-log-stream">
      {logs.length === 0 ? (
        <p className="empty-log">
          等待事件… 加任务后此处应出现 TASK_REFINE_* / TASK_INJECT；若仅见 TASK_QUEUE_WAIT_PTY，请先等左侧终端 shell 就绪。
        </p>
      ) : (
        logs.map((log, index) => (
          <div key={index} className="log-entry">
            <span className="log-action">{log.action}</span>
            {log.taskId ? (
              <span className="log-backend"> [task:{log.taskId.slice(0, 8)}…]</span>
            ) : null}
            {log.backend ? (
              <span className="log-backend"> [{log.backend}]</span>
            ) : null}
            {log.autoReplied ? <span className="log-auto"> 自动回复 y</span> : null}
            <span className="log-thought">{log.thought}</span>
          </div>
        ))
      )}
    </div>
  );
}
