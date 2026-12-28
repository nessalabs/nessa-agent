import type {
  WorkflowForm,
  WorkflowLink,
  WorkflowPlace,
  WorkflowStarts,
  WorkflowStep,
  WorkflowStepKind,
  WorkflowWay,
} from "@nessa/client"

import { places } from "./map"

export type AddedKind = Exclude<WorkflowStepKind, "start">

export interface Exit {
  readonly from: string
  readonly when?: WorkflowWay
}

export const START = "start"

const names: Readonly<Record<AddedKind, string>> = {
  if: "Check",
  ask: "Ask me",
  agent: "Ask an agent",
  script: "Run a script",
  stop: "Stop here",
}

export function emptyForm(name: string): WorkflowForm {
  return { name, steps: [{ stepId: START, name: "Start", kind: "start" }], links: [] }
}

export function stepOf(form: WorkflowForm, stepId: string): WorkflowStep | undefined {
  return form.steps.find((step) => step.stepId === stepId)
}

export function chooses(step: WorkflowStep): boolean {
  return step.kind === "if" || step.kind === "ask"
}

export function exitsOf(step: WorkflowStep): readonly Exit[] {
  const from = step.stepId
  if (step.kind === "stop") return []
  return chooses(step)
    ? [
        { from, when: "yes" },
        { from, when: "no" },
      ]
    : [{ from }]
}

export function leavingBy(form: WorkflowForm, exit: Exit): readonly WorkflowLink[] {
  return form.links.filter((link) => link.from === exit.from && link.when === exit.when)
}

export function linkKey({ from, to, when }: WorkflowLink): string {
  return `${from} ${to} ${when ?? ""}`
}

export function reaches(form: WorkflowForm, from: string, to: string): boolean {
  const seen = new Set<string>()
  const open = [from]
  for (let at = open.pop(); at !== undefined; at = open.pop()) {
    if (at === to) return true
    if (seen.has(at)) continue
    seen.add(at)
    for (const link of form.links) if (link.from === at) open.push(link.to)
  }
  return false
}

export function newStep(form: WorkflowForm, kind: AddedKind): WorkflowStep {
  let number = 1
  while (stepOf(form, `${kind}${number}`)) number += 1
  const step = { stepId: `${kind}${number}`, name: names[kind], kind }
  switch (kind) {
    case "if":
      return { ...step, text: "", code: "" }
    case "script":
      return { ...step, code: "" }
    case "ask":
    case "agent":
      return { ...step, text: "" }
    case "stop":
      return step
  }
}

function linked({ from, when }: Exit, to: string): WorkflowLink {
  return when === undefined ? { from, to } : { from, to, when }
}

export function withStepAfter(
  form: WorkflowForm,
  exit: Exit,
  step: WorkflowStep,
): WorkflowForm {
  return {
    ...form,
    steps: [...form.steps, step],
    links: [...form.links, linked(exit, step.stepId)],
  }
}

export function withStepOn(
  form: WorkflowForm,
  link: WorkflowLink,
  step: WorkflowStep,
): WorkflowForm {
  const [on] = exitsOf(step)
  const links = form.links.flatMap((each) =>
    linkKey(each) === linkKey(link)
      ? [linked(link, step.stepId), ...(on ? [linked(on, link.to)] : [])]
      : [each],
  )
  return { ...form, steps: [...form.steps, step], links }
}

export type NoLink = "circle" | "there" | "start"

export function whyNoLink(
  form: WorkflowForm,
  exit: Exit,
  to: string,
): NoLink | undefined {
  if (to === START) return "start"
  if (reaches(form, to, exit.from)) return "circle"
  if (leavingBy(form, exit).some((link) => link.to === to)) return "there"
  return undefined
}

export function withLink(form: WorkflowForm, exit: Exit, to: string): WorkflowForm {
  if (whyNoLink(form, exit, to) !== undefined) return form
  return { ...form, links: [...form.links, linked(exit, to)] }
}

export function withoutLink(form: WorkflowForm, link: WorkflowLink): WorkflowForm {
  const cut = linkKey(link)
  return { ...form, links: form.links.filter((each) => linkKey(each) !== cut) }
}

export function withoutStep(form: WorkflowForm, stepId: string): WorkflowForm {
  if (stepId === START) return form
  const step = stepOf(form, stepId)
  const after = form.links.filter((link) => link.from === stepId)
  const next = step && chooses(step) ? after.slice(0, 1) : after
  const kept = form.links.filter((link) => link.from !== stepId && link.to !== stepId)
  const links = form.links
    .filter((link) => link.to === stepId)
    .flatMap((link) => next.map(({ to }) => ({ ...link, to })))
    .filter((link) => !kept.some((each) => linkKey(each) === linkKey(link)))
  return {
    ...form,
    steps: form.steps.filter((step) => step.stepId !== stepId),
    links: [...kept, ...links],
  }
}

export function withStep(
  form: WorkflowForm,
  stepId: string,
  change: Partial<Pick<WorkflowStep, "name" | "text" | "code">>,
): WorkflowForm {
  const steps = form.steps.map((step) =>
    step.stepId === stepId ? { ...step, ...change } : step,
  )
  return { ...form, steps }
}

export function withStarts(
  form: WorkflowForm,
  starts: WorkflowStarts | undefined,
): WorkflowForm {
  const { starts: _, ...rest } = form
  return starts ? { ...rest, starts } : rest
}

const farthest = 32_000

export function withPlace(
  form: WorkflowForm,
  stepId: string,
  { x, y }: WorkflowPlace,
): WorkflowForm {
  const near = (value: number) =>
    Math.round(Math.max(-farthest, Math.min(farthest, value)))
  const at = new Map([...places(form), [stepId, { x, y }]])
  const steps = form.steps.map((step) => {
    const place = at.get(step.stepId)
    return place ? { ...step, place: { x: near(place.x), y: near(place.y) } } : step
  })
  return { ...form, steps }
}
