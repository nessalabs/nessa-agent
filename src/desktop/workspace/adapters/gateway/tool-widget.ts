import type { SessionTool } from "@nessa/client/internal"
import { toolWidget, type Part } from "../../model/transcript"

export function gatewayToolWidget(
  conversationId: string,
  tool: SessionTool,
): Extract<Part, { kind: "widget" }> | null {
  return toolWidget({
    sessionId: conversationId,
    executionId: tool.turnId,
    toolId: tool.toolId,
    ...(tool.mcp ? { mcp: tool.mcp } : {}),
  })
}
