import { useEffect, useRef } from "react";
import { Terminal as XTerm } from "xterm";
import { FitAddon } from "xterm-addon-fit";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { spawnAiCliSessionWithFallback } from "../lib/aiCliSpawnOrder";
import "xterm/css/xterm.css";

interface TerminalProps {
  workspacePath: string;
  /** 与 `.xuanwu/settings.toml` 中 `preferred_cli` 一致 */
  preferredCli: string;
}

export function Terminal({ workspacePath, preferredCli }: TerminalProps) {
  const terminalRef = useRef<HTMLDivElement>(null);
  const xtermRef = useRef<XTerm | null>(null);
  const hasSpawned = useRef(false);

  useEffect(() => {
    if (!terminalRef.current) return;

    const xterm = new XTerm({
      theme: {
        background: "#020617",
        foreground: "#f8fafc",
        cursor: "#fbbf24",
        selectionBackground: "rgba(202, 138, 4, 0.3)",
        black: '#0f172a',
        red: '#ef4444',
        green: '#22c55e',
        yellow: '#eab308',
        blue: '#3b82f6',
        magenta: '#a855f7',
        cyan: '#06b6d4',
        white: '#f8fafc',
      },
      cursorBlink: true,
      fontFamily: "Fira Code, monospace",
      fontSize: 14,
      allowProposedApi: true,
    });

    const fitAddon = new FitAddon();
    xterm.loadAddon(fitAddon);
    xterm.open(terminalRef.current);
    xterm.focus();
    xtermRef.current = xterm;

    const resizeObserver = new ResizeObserver(() => {
      try {
        if (terminalRef.current && terminalRef.current.clientWidth > 0) {
          fitAddon.fit();
          invoke("pt_resize", {
            rows: xterm.rows,
            cols: xterm.cols,
          }).catch(console.error);
        }
      } catch (e) {
        console.warn("Terminal fit failed gracefully:", e);
      }
    });

    resizeObserver.observe(terminalRef.current);

    // Diagnostics
    if (!hasSpawned.current) {
      xterm.writeln("\x1b[1;36m[xuanwu]\x1b[0m Initializing terminal engine...");
      xterm.writeln(`\x1b[1;36m[xuanwu]\x1b[0m Target: \x1b[1;33m${preferredCli || "default shell"}\x1b[0m`);
      
      hasSpawned.current = true;
      void spawnAiCliSessionWithFallback(
        workspacePath,
        preferredCli,
        invoke,
        (cmd, err) => {
          xterm.writeln(`\x1b[1;31m[xuanwu] Error spawning ${String(cmd)}:\x1b[0m ${String(err)}`);
          console.warn(`Failed to spawn ${String(cmd)}, trying next:`, err);
        }
      ).catch((e) => {
        xterm.writeln(`\x1b[1;31m[xuanwu] Critical spawn failure:\x1b[0m ${String(e)}`);
        console.error(e);
      });
    } else {
      // Handle React strict-mode remount smoothly
      xterm.writeln("\x1b[1;36m[xuanwu]\x1b[0m Engine re-attached locally.");
      invoke("p_input", { data: "\r" }).catch(console.error);
    }

    // 2. Listen for output
    const unlisten = listen<{ sessionId: string; data: string }>("pt_output", (event) => {
      xterm.write(event.payload.data);
    });

    // 3. Handle input
    xterm.onData((data) => {
      invoke("p_input", { data }).catch(console.error);
    });

    return () => {
      resizeObserver.disconnect();
      unlisten.then((u) => u());
      xterm.dispose();
    };
  }, [workspacePath, preferredCli]);

  return (
    <div
      ref={terminalRef}
      style={{
        width: "100%",
        height: "100%",
        padding: "16px",
        backgroundColor: "transparent",
      }}
    />
  );
}
