import { Server } from "@modelcontextprotocol/sdk/server/index.js";
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
} from "@modelcontextprotocol/sdk/types.js";
import { z } from "zod";

const server = new Server(
  {
    name: "xuanwu-mcp-debug",
    version: "0.1.0",
  },
  {
    capabilities: {
      tools: {},
    },
  }
);

/**
 * Tool: list_windows
 * Returns active window labels from the Tauri SessionManager.
 */
server.setRequestHandler(ListToolsRequestSchema, async () => {
  return {
    tools: [
      {
        name: "list_active_windows",
        description: "List all active xuanwu Tauri windows and their session IDs.",
        inputSchema: {
          type: "object",
          properties: {},
        },
      },
      {
        name: "inspect_pty_buffer",
        description: "Read the last 1024 bytes of a terminal session PTY buffer.",
        inputSchema: {
          type: "object",
          properties: {
            session_id: { type: "string" },
          },
          required: ["session_id"],
        },
      },
    ],
  };
});

/**
 * Tool handlers
 */
server.setRequestHandler(CallToolRequestSchema, async (request) => {
  switch (request.params.name) {
    case "list_active_windows": {
      // In a real implementation, this would fetch from the Tauri API port
      return {
        content: [
          {
            type: "text",
            text: JSON.stringify([
              { label: "main", session_id: "main-001", status: "Active" },
              { label: "isolated-1", session_id: "iso-999", status: "Idle" },
            ]),
          },
        ],
      };
    }
    case "inspect_pty_buffer": {
      const { session_id } = z.object({ session_id: z.string() }).parse(request.params.arguments);
      return {
        content: [
          {
            type: "text",
            text: `[DEBUG] Buffer for ${session_id}: \n...\n(terminal content here)`,
          },
        ],
      };
    }
    default:
      throw new Error("Tool not found");
  }
});

async function main() {
  const transport = new StdioServerTransport();
  await server.connect(transport);
  console.error("Xuanwu MCP Debug Server running on stdio");
}

main().catch((error) => {
  console.error("Server error:", error);
  process.exit(1);
});
