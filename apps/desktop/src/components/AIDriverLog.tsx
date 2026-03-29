import { useState, useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

interface LogMessage {
  thought: string;
  action: string;
  backend?: string;
  autoReplied?: boolean;
}

export function AIDriverLog() {
  const [logs, setLogs] = useState<LogMessage[]>([]);

  useEffect(() => {
    const unlisten = listen<LogMessage>("ai_driver_msg", (event) => {
      setLogs((prev) => [...prev, event.payload]);
    });

    return () => {
      unlisten.then((u) => u());
    };
  }, []);

  return (
    <div className="ai-log-stream">
      {logs.length === 0 ? (
        <p className="empty-log">Awaiting CLI events...</p>
      ) : (
        logs.map((log, index) => (
          <div key={index} className="log-entry">
            <span className="log-action">{log.action}</span>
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
