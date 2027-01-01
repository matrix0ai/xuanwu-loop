import { readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
} from "@modelcontextprotocol/sdk/types.js";

type Args = Record<string, unknown>;

interface Tool {
  description: string;
  properties?: Record<string, { type: string; description: string }>;
  required?: string[];
  request: (args: Args) => { path: string; body?: Args };
}

const repo = { type: "string", description: "Absolute path of a repo already opened in xuanwu" };
const taskId = { type: "string", description: "Task id from list_tasks" };

const query = (path: string, params: Args) =>
  `${path}?${new URLSearchParams(Object.fromEntries(Object.entries(params).map(([k, v]) => [k, String(v)])))}`;

const TOOLS: Record<string, Tool> = {
  list_projects: {
    description: "Repos known to xuanwu, with the status of each task.",
    request: () => ({ path: "/v1/projects" }),
  },
  list_tasks: {
    description: "Tasks of one repo: status, loops run, schedule and why one is blocked.",
    properties: { repo },
    required: ["repo"],
    request: (a) => ({ path: query("/v1/tasks", { repo: a.repo }) }),
  },
  add_task: {
    description:
      "Queue a task. xuanwu runs it unattended as soon as the repo's queue is free. A schedule (every) waits for the user to confirm it.",
    properties: {
      repo,
      title: { type: "string", description: "What to do, self-contained" },
      notes: { type: "string", description: "Context and how to tell it is finished" },
      maxLoops: { type: "number", description: "How many times to run the task, default 1" },
      every: { type: "string", description: "Optional repeat, such as 30m, 2h or 1d" },
    },
    required: ["repo", "title"],
    request: (a) => ({ path: "/v1/tasks", body: a }),
  },
  cancel_task: {
    description: "Cancel a queued or running task. Blocked tasks are the user's to handle.",
    properties: { repo, taskId },
    required: ["repo", "taskId"],
    request: (a) => ({ path: "/v1/tasks/cancel", body: a }),
  },
  get_task_log: {
    description: "The Xuanwu agent's decisions for a task.",
    properties: { repo, taskId },
    required: ["repo", "taskId"],
    request: (a) => ({ path: query("/v1/task_log", { repo: a.repo, taskId: a.taskId }) }),
  },
  list_active_windows: {
    description: "Debug: terminal sessions of the running app.",
    request: () => ({ path: "/v1/sessions" }),
  },
  inspect_pty_buffer: {
    description: "Debug: tail of a session's terminal output.",
    properties: {
      session_id: { type: "string", description: "Window label from list_active_windows" },
      max_bytes: { type: "number", description: "Default 8192, max 65536" },
    },
    required: ["session_id"],
    request: (a) => ({
      path: query("/v1/buffer", { label: a.session_id, max: a.max_bytes ?? 8192 }),
    }),
  },
  get_ai_driver_state: {
    description: "Debug: recent log entries of all projects.",
    request: () => ({ path: "/v1/ai_driver_log" }),
  },
};

/** The app writes this file at start; it changes on every launch. */
function bridge(): { port: number; token: string } {
  return JSON.parse(readFileSync(join(homedir(), ".xuanwu", "bridge.json"), "utf8"));
}

async function call(tool: Tool, args: Args): Promise<{ text: string; isError: boolean }> {
  const { path, body } = tool.request(args);
  try {
    const { port, token } = bridge();
    const res = await fetch(`http://127.0.0.1:${port}${path}`, {
      method: body ? "POST" : "GET",
      headers: {
        Authorization: `Bearer ${token}`,
        ...(body ? { "Content-Type": "application/json" } : {}),
      },
      body: body ? JSON.stringify(body) : undefined,
    });
    const text = await res.text();
    return { text: res.ok ? text : `[HTTP ${res.status}] ${text}`, isError: !res.ok };
  } catch (e) {
    return { text: `xuanwu is not reachable. Is the app running? (${String(e)})`, isError: true };
  }
}

const server = new Server(
  { name: "xuanwu", version: "0.4.0" },
  { capabilities: { tools: {} } }
);

server.setRequestHandler(ListToolsRequestSchema, async () => ({
  tools: Object.entries(TOOLS).map(([name, t]) => ({
    name,
    description: t.description,
    inputSchema: {
      type: "object" as const,
      properties: t.properties ?? {},
      required: t.required ?? [],
    },
  })),
}));

server.setRequestHandler(CallToolRequestSchema, async (request) => {
  const tool = TOOLS[request.params.name];
  if (!tool) throw new Error("Tool not found");
  const args: Args = request.params.arguments ?? {};
  const missing = (tool.required ?? []).filter((k) => args[k] === undefined);
  if (missing.length) throw new Error(`Missing: ${missing.join(", ")}`);
  const { text, isError } = await call(tool, args);
  return { content: [{ type: "text" as const, text }], isError };
});

server.connect(new StdioServerTransport()).catch((error) => {
  console.error("Server error:", error);
  process.exit(1);
});
