export type AgentPlanStatus = "pending" | "in_progress" | "done" | "failed" | "skipped"

export interface AgentPlanStep {
  readonly text: string
  readonly status: AgentPlanStatus
  readonly note?: string
}

/**
 * The agent's plan as its newest successful `update_plan` call on the
 * nessa-agents server says. `version` names that call, so a pill the person
 * removed comes back when the agent updates the plan.
 */
export interface AgentPlan {
  readonly version: string
  readonly executionId: string
  readonly steps: readonly AgentPlanStep[]
  /** The plan's turn, or a later one, is still running. */
  readonly running: boolean
}

export const PLAN_SERVER = "nessa-agents"
export const PLAN_TOOL = "update_plan"
const MAX_STEPS = 64
const MAX_TEXT = 200

export interface PlanToolCall {
  readonly executionId: string
  readonly toolId: string
  readonly status: string
  readonly input: string
  readonly mcp?: { readonly server: string; readonly tool: string }
}

export interface PlanTurn {
  readonly executionId: string
  readonly working: boolean
}

export const isPlanCall = (tool: Pick<PlanToolCall, "mcp">) =>
  tool.mcp?.server === PLAN_SERVER && tool.mcp.tool === PLAN_TOOL

const STATUSES: ReadonlySet<string> = new Set([
  "pending",
  "in_progress",
  "done",
  "failed",
  "skipped",
])

const line = (value: unknown): value is string =>
  typeof value === "string" &&
  value.trim().length > 0 &&
  Array.from(value.trim()).length <= MAX_TEXT &&
  !Array.from(value.trim()).some(
    (ch) => ch.charCodeAt(0) < 0x20 || ch.charCodeAt(0) === 0x7f,
  )

export function planSteps(input: string): readonly AgentPlanStep[] | undefined {
  let parsed: unknown
  try {
    parsed = JSON.parse(input)
  } catch {
    return undefined
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed))
    return undefined
  const steps = (parsed as { steps?: unknown }).steps
  if (!Array.isArray(steps) || steps.length > MAX_STEPS) return undefined
  const out: AgentPlanStep[] = []
  for (const step of steps) {
    if (typeof step !== "object" || step === null) return undefined
    const { text, status, note } = step as Record<string, unknown>
    if (!line(text) || typeof status !== "string" || !STATUSES.has(status))
      return undefined
    if (note !== undefined && !line(note)) return undefined
    out.push({
      text: text.trim(),
      status: status as AgentPlanStatus,
      ...(note === undefined ? {} : { note: (note as string).trim() }),
    })
  }
  return out
}

const settledCall = (status: string) =>
  status !== "pending" && status !== "running" && status !== "failed"

const finished = (steps: readonly AgentPlanStep[]) =>
  steps.length > 0 &&
  steps.every((step) => step.status === "done" || step.status === "skipped")

/**
 * The plan to show for a conversation: its newest successful plan call, by
 * turn order then call order. None when that call cleared the plan, or when
 * the plan finished and the person has since started another turn.
 */
export function agentPlan(
  turns: readonly PlanTurn[],
  tools: readonly PlanToolCall[],
): AgentPlan | undefined {
  const order = new Map(turns.map((turn, index) => [turn.executionId, index]))
  let best:
    | { turn: number; call: number; tool: PlanToolCall; steps: readonly AgentPlanStep[] }
    | undefined
  tools.forEach((tool, call) => {
    if (!isPlanCall(tool) || !settledCall(tool.status)) return
    const turn = order.get(tool.executionId)
    if (turn === undefined) return
    if (best && (turn < best.turn || (turn === best.turn && call < best.call))) return
    const steps = planSteps(tool.input)
    if (steps) best = { turn, call, tool, steps }
  })
  if (!best || best.steps.length === 0) return undefined
  const later = turns.slice(best.turn + 1)
  if (finished(best.steps) && later.length > 0) return undefined
  return {
    version: `${best.tool.executionId}/${best.tool.toolId}`,
    executionId: best.tool.executionId,
    steps: best.steps,
    running: turns.slice(best.turn).some((turn) => turn.working),
  }
}
