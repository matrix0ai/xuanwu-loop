import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
} from "@modelcontextprotocol/sdk/types.js";
import { z } from "zod";

/**
 * 与桌面端 `mcp_http.rs` 对齐：须先启动 xuanwu 且设置 `XUANWU_MCP_HTTP_PORT`
 *（与 Rust 相同端口）。可选 `XUANWU_MCP_HTTP_TOKEN`。
 */
const MCP_BASE =
  process.env.XUANWU_MCP_HTTP_BASE?.replace(/\/$/, "") ||
  `http://127.0.0.1:${process.env.XUANWU_MCP_HTTP_PORT ?? "9847"}`;
const MCP_TOKEN = process.env.XUANWU_MCP_HTTP_TOKEN;

async function mcpFetch(path: string): Promise<Response> {
  const headers = new Headers();
  if (MCP_TOKEN) {
    headers.set("Authorization", `Bearer ${MCP_TOKEN}`);
  }
  return fetch(`${MCP_BASE}${path}`, { headers });
}

const server = new Server(
  {
    name: "xuanwu-mcp-debug",
    version: "0.3.0",
  },
  {
    capabilities: {
      tools: {},
    },
  }
);

server.setRequestHandler(ListToolsRequestSchema, async () => {
  return {
    tools: [
      {
        name: "list_active_windows",
        description:
          "List PTY sessions from the running xuanwu app (GET /v1/sessions). Requires XUANWU_MCP_HTTP_PORT set when launching the desktop app.",
        inputSchema: {
          type: "object",
          properties: {},
        },
      },
      {
        name: "inspect_pty_buffer",
        description:
          "Read a tail slice of the PTY buffer for a window label (usually 'main'). Query: /v1/buffer?label=&max=",
        inputSchema: {
          type: "object",
          properties: {
            session_id: {
              type: "string",
              description: "Tauri window label / session id (e.g. main)",
            },
            max_bytes: {
              type: "number",
              description: "Optional max tail bytes (default 8192, max 65536)",
            },
          },
          required: ["session_id"],
        },
      },
      {
        name: "get_ai_driver_state",
        description:
          "Recent AI Driver log entries (same as UI stream), from GET /v1/ai_driver_log. Max ~200 entries in memory.",
        inputSchema: {
          type: "object",
          properties: {},
        },
      },
      {
        name: "get_http_bridge_meta",
        description:
          "GET /v1/meta — crate version, API revision, route list, whether Bearer auth is configured on the desktop process.",
        inputSchema: {
          type: "object",
          properties: {},
        },
      },
    ],
  };
});

server.setRequestHandler(CallToolRequestSchema, async (request) => {
  switch (request.params.name) {
    case "list_active_windows": {
      const res = await mcpFetch("/v1/sessions");
      const text = await res.text();
      if (!res.ok) {
        return {
          content: [
            {
              type: "text",
              text: `[HTTP ${res.status}] ${text}\n提示：请先启动 xuanwu 并在同一环境设置 XUANWU_MCP_HTTP_PORT（与桌面进程一致）。`,
            },
          ],
        };
      }
      return {
        content: [{ type: "text", text }],
      };
    }
    case "inspect_pty_buffer": {
      const { session_id, max_bytes } = z
        .object({
          session_id: z.string(),
          max_bytes: z.number().optional(),
        })
        .parse(request.params.arguments);
      const q = new URLSearchParams({ label: session_id });
      if (max_bytes != null) {
        q.set("max", String(max_bytes));
      }
      const res = await mcpFetch(`/v1/buffer?${q.toString()}`);
      const text = await res.text();
      if (!res.ok) {
        return {
          content: [
            {
              type: "text",
              text: `[HTTP ${res.status}] ${text}`,
            },
          ],
        };
      }
      return {
        content: [{ type: "text", text }],
      };
    }
    case "get_ai_driver_state": {
      const res = await mcpFetch("/v1/ai_driver_log");
      const text = await res.text();
      if (!res.ok) {
        return {
          content: [
            {
              type: "text",
              text: `[HTTP ${res.status}] ${text}`,
            },
          ],
        };
      }
      return {
        content: [{ type: "text", text }],
      };
    }
    case "get_http_bridge_meta": {
      const res = await mcpFetch("/v1/meta");
      const text = await res.text();
      if (!res.ok) {
        return {
          content: [
            {
              type: "text",
              text: `[HTTP ${res.status}] ${text}`,
            },
          ],
        };
      }
      return {
        content: [{ type: "text", text }],
      };
    }
    default:
      throw new Error("Tool not found");
  }
});

async function main() {
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error(
    `Xuanwu MCP Debug Server (stdio) — HTTP bridge: ${MCP_BASE} (set XUANWU_MCP_HTTP_PORT in app env)`
  );
}

main().catch((error) => {
  console.error("Server error:", error);
  process.exit(1);
});
