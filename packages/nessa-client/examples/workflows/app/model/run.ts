import type {
  WorkflowForm,
  WorkflowLink,
  WorkflowRun,
  WorkflowRunStep,
} from "@nessa/client"

import { chooses, linkKey, stepOf } from "./form"

export function isGoing(run: Pick<WorkflowRun, "standing"> | undefined): boolean {
  return run?.standing === "running" || run?.standing === "stopping"
}

export function seenStep(
  run: WorkflowRun | undefined,
  stepId: string,
): WorkflowRunStep | undefined {
  return run?.steps.find((step) => step.stepId === stepId)
}

export function askingStep(run: WorkflowRun | undefined): string | undefined {
  if (run?.standing !== "running") return undefined
  return run.steps.find((step) => step.standing === "asking")?.stepId
}

export function stepsNow(run: WorkflowRun | undefined): readonly string[] {
  if (!run) return []
  return run.steps
    .filter(({ standing }) => standing === "now" || standing === "asking")
    .map(({ stepId }) => stepId)
}

export function wasTaken(run: WorkflowRun | undefined, link: WorkflowLink): boolean {
  const from = seenStep(run, link.from)
  return from?.standing === "done" && (link.when === undefined || link.when === from.way)
}

export type Lit = ReadonlyMap<string, number>

const FILLS_IN_SECONDS = 0.7

export function litAfter(
  form: WorkflowForm,
  run: WorkflowRun | undefined,
  lit: Lit,
  seconds: number,
): Lit {
  const taken = form.links.filter((link) => wasTaken(run, link))
  const full = (link: WorkflowLink) => (lit.get(linkKey(link)) ?? 0) >= 1
  return new Map(
    taken.map((link) => {
      const waits = taken.some((before) => before.to === link.from && !full(before))
      const so = lit.get(linkKey(link)) ?? 0
      return [linkKey(link), waits ? so : Math.min(1, so + seconds / FILLS_IN_SECONDS)]
    }),
  )
}

export function allLit(form: WorkflowForm, run: WorkflowRun | undefined): Lit {
  return new Map(
    form.links.filter((link) => wasTaken(run, link)).map((link) => [linkKey(link), 1]),
  )
}

export function isFilling(lit: Lit): boolean {
  return [...lit.values()].some((so) => so < 1)
}

export function givenTo(
  form: WorkflowForm,
  run: WorkflowRun | undefined,
  stepId: string,
): readonly WorkflowRunStep[] {
  const seen = new Set<string>()
  const given: WorkflowRunStep[] = []
  const open = [stepId]
  for (let at = open.shift(); at !== undefined; at = open.shift()) {
    for (const link of form.links) {
      if (link.to !== at || seen.has(link.from) || !wasTaken(run, link)) continue
      seen.add(link.from)
      const from = stepOf(form, link.from)
      const gave = seenStep(run, link.from)
      if (!from || !gave) continue
      if (chooses(from)) open.push(link.from)
      else if (gave.gave !== undefined && gave.gave !== "null") given.push(gave)
    }
  }
  return given
}
