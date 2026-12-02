export type AgentPlanStatus = "pending" | "in_progress" | "done" | "failed" | "skipped"

export interface AgentPlanStep {
  readonly text: string
  readonly status: AgentPlanStatus
  readonly note?: string
}

/**
 * The agent's plan as the gateway's view gives it (`ConversationAgentPlan`).
 * `version` names the call that set it, so a pill the person removed comes
 * back when the agent updates the plan.
 */
export interface AgentPlan {
  readonly version: string
  readonly executionId: string
  readonly steps: readonly AgentPlanStep[]
  readonly running: boolean
}

/** A call the view lists that is drawn as the plan, never as a step. */
export const isPlanCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
}) => tool.mcp?.server === "nessa-agents" && tool.mcp.tool === "update_plan"
