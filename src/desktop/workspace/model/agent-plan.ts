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

/** The server of Nessa's own agent tools (the plan, threads), by the name the gateway configures it under. */
export const NESSA_AGENT_TOOLS = "nessa-agents"

/** A call the view lists that is drawn as the plan, never as a step. */
export const isPlanCall = (tool: {
  readonly mcp?: { readonly server: string; readonly tool: string }
}) => tool.mcp?.server === NESSA_AGENT_TOOLS && tool.mcp.tool === "update_plan"
