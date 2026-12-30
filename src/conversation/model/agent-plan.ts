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

export interface PlanWords {
  readonly place: string
  readonly step: string
  readonly note?: string
}

const counted = (count: number): string => `${count} ${count === 1 ? "step" : "steps"}`

export function planWords(plan: AgentPlan): PlanWords {
  const { steps } = plan
  const total = steps.length
  const stood = (status: AgentPlanStatus) =>
    steps.filter((step) => step.status === status).length
  const done = stood("done")
  const skipped = stood("skipped")
  const at = (status: AgentPlanStatus) =>
    steps.findIndex((step) => step.status === status)
  const live = plan.running ? at("in_progress") : -1
  if (live < 0 && done + skipped === total) {
    const step = steps[total - 1]?.text ?? ""
    return skipped === 0
      ? { place: total === 1 ? "The step is done" : `All ${total} steps done`, step }
      : { place: `${counted(done)} done, ${skipped} skipped`, step }
  }
  const failed = at("failed")
  const waiting = steps.findIndex(
    ({ status }) => status === "pending" || status === "in_progress",
  )
  const shown = [live, plan.running ? waiting : failed, failed, waiting].find(
    (index) => index >= 0,
  )
  const step = shown === undefined ? undefined : steps[shown]
  if (shown === undefined || !step) return { place: `${done} of ${total} done`, step: "" }
  const place =
    step.status === "failed"
      ? `Step ${shown + 1} could not be done`
      : plan.running
        ? `Step ${shown + 1} of ${total}`
        : `Stopped at step ${shown + 1} of ${total}`
  return {
    place,
    step: step.text,
    ...(step.note === undefined ? {} : { note: step.note }),
  }
}
