import { useEffect, useRef } from "react";
import { Terminal as XTerm } from "xterm";
import { FitAddon } from "xterm-addon-fit";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { invoke } from "@tauri-apps/api/core";
import { normalizeTheme, terminalTheme, useTheme } from "../lib/theme";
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
  const theme = useTheme();
  useEffect(() => {
    if (xtermRef.current) xtermRef.current.options.theme = terminalTheme(theme);
  }, [theme]);
  const hasSpawned = useRef(false);

  useEffect(() => {
    if (!terminalRef.current) return;

    const xterm = new XTerm({
      theme: terminalTheme(normalizeTheme(document.documentElement.dataset.theme)),
      cursorBlink: true,
      fontFamily: 'Menlo, "JetBrains Mono", monospace',
      macOptionClickForcesSelection: true,
      fontSize: 14,
      allowProposedApi: true,
    });

    const fitAddon = new FitAddon();
    xterm.loadAddon(fitAddon);
    xterm.open(terminalRef.current);
    xterm.focus();
    xtermRef.current = xterm;

    // xterm sends a plain CR for Shift+Enter; CLIs read ESC CR as "new line".
    xterm.attachCustomKeyEventHandler((e) => {
      if (e.key !== "Enter" || !e.shiftKey) return true;
      e.preventDefault();
      if (e.type === "keydown") invoke("p_input", { data: "\x1b\r" }).catch(console.error);
      return false;
    });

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
      xterm.writeln("\x1b[1;36m[Xuanwu]\x1b[0m Initializing terminal engine...");
      xterm.writeln(`\x1b[1;36m[Xuanwu]\x1b[0m Target: \x1b[1;33m${preferredCli || "default shell"}\x1b[0m`);
      
      hasSpawned.current = true;
      void spawnAiCliSessionWithFallback(
        workspacePath,
        preferredCli,
        invoke,
        (cmd, err) => {
          xterm.writeln(`\x1b[1;31m[Xuanwu] Error spawning ${String(cmd)}:\x1b[0m ${String(err)}`);
          console.warn(`Failed to spawn ${String(cmd)}, trying next:`, err);
        }
      )
        .catch((e) => {
          xterm.writeln(`\x1b[1;31m[Xuanwu] Critical spawn failure:\x1b[0m ${String(e)}`);
          console.error(e);
        });
    } else {
      // Same React tree instance, workspace/CLI unchanged: effect re-ran after fit/attach only.
      // Never inject PTY keys unless the user types (no synthetic Enter).
      xterm.writeln("\x1b[1;36m[Xuanwu]\x1b[0m Engine re-attached locally.");
    }

    // 2. Listen for output
    const unlisten = getCurrentWebviewWindow().listen<{ sessionId: string; data: string }>("pt_output", (event) => {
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
    // FitAddon measures the host without subtracting its padding, so the padding sits outside.
    <div style={{ width: "100%", height: "100%", padding: "4px 0 0 6px" }}>
      <div ref={terminalRef} style={{ width: "100%", height: "100%" }} />
    </div>
  );
}
