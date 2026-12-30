export type AgentPlanStatus = "pending" | "in_progress" | "done" | "failed" | "skipped"

export interface AgentPlanStep {
  readonly text: string
  readonly status: AgentPlanStatus
  readonly note?: string
}

export interface AgentPlan {
  readonly version: string
  readonly turnId: string
  readonly steps: readonly AgentPlanStep[]
  readonly running: boolean
}

export const NESSA_AGENT_TOOLS = "nessa-agents"

export const isPlanCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
}) => tool.mcp?.server === NESSA_AGENT_TOOLS && tool.mcp.tool === "update_plan"

export const sameAgentPlan = (
  a: AgentPlan | undefined,
  b: AgentPlan | undefined,
): boolean =>
  a === b ||
  (a !== undefined &&
    b !== undefined &&
    a.version === b.version &&
    a.turnId === b.turnId &&
    a.running === b.running)
