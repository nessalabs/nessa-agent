import { planProgress } from "@nessa-ui/react/plan-steps"
import type { AgentPlan, AgentView, FigureView } from "../model"

export interface PlanWords {
  readonly place: string
  readonly step?: string
}

export function planWords({ steps, running }: AgentPlan): PlanWords {
  const { finished, focus, total } = planProgress(steps, running)
  if (finished) {
    const skipped = steps.filter(({ status }) => status === "skipped").length
    if (skipped > 0) return { place: `${total - skipped} done, ${skipped} skipped` }
    return { place: total === 1 ? "The step is done" : `All ${total} steps done` }
  }
  const shown = steps[focus]
  const place =
    shown?.status === "failed"
      ? `Step ${focus + 1} could not be done`
      : running
        ? `Step ${focus + 1} of ${total}`
        : `Stopped at step ${focus + 1} of ${total}`
  return shown ? { place, step: shown.text } : { place }
}

export const planAnswer = (
  plan: AgentPlan | undefined,
  views: readonly AgentView[] | undefined,
): FigureView | undefined =>
  plan?.steps.length && planProgress(plan.steps, plan.running).finished
    ? views?.find((view): view is FigureView => view.figure !== undefined)
    : undefined
