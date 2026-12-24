import type { WorkflowForm, WorkflowStep } from "@nessa/client"

import type { Desk } from "../desk"
import { exitsOf, leavingBy, withStep, type Exit } from "../model/form"
import { inOrder } from "../model/map"
import { label } from "../model/words"
import { make } from "./make"

const hints = {
  if: "({ start, steps }) => start.amount > 50",
  script: "({ start, steps }) => ({ total: 2 })",
} as const

function word(kind: "call" | "text" | "gap", text: string): HTMLElement {
  return make("span", { className: kind }, text)
}

function next(form: WorkflowForm, exit: Exit): readonly (Node | string)[] {
  const to = leavingBy(form, exit).map((link) => link.to)
  if (to.length === 0) return exit.when ? [word("gap", "/* missing */")] : ["stop"]
  const names = to.flatMap((id, index) => [
    ...(index > 0 ? [", "] : []),
    word("text", JSON.stringify(id)),
  ])
  return to.length > 1 ? ["[", ...names, "]"] : names
}

function lineOf(form: WorkflowForm, step: WorkflowStep): readonly (Node | string)[] {
  const says = step.text ? [", ", word("text", JSON.stringify(step.text))] : []
  const ways = exitsOf(step).flatMap((exit, index) => [
    index > 0 ? ", " : "",
    `${exit.when ?? "then"}: `,
    ...next(form, exit),
  ])
  return [
    word("call", step.kind),
    "(",
    word("text", JSON.stringify(step.stepId)),
    ...says,
    ...(ways.length > 0 ? [", { ", ...ways, " }"] : []),
    ")",
  ]
}

const filled = new WeakMap<HTMLElement, WorkflowForm>()

export function fillScript(panel: HTMLElement, desk: Desk): void {
  const { opened } = desk.state()
  if (!opened || panel.contains(document.activeElement)) return
  const { form } = opened
  if (filled.get(panel) === form) return
  filled.set(panel, form)
  const lines = inOrder(form).flatMap((stepId) => {
    const step = form.steps.find((each) => each.stepId === stepId)
    if (!step) return []
    const line = make("div", { className: "line" }, ...lineOf(form, step))
    if (step.kind !== "if" && step.kind !== "script") return [line]
    const code = make("textarea", {
      value: step.code ?? "",
      placeholder: hints[step.kind],
      spellcheck: false,
      maxLength: 16_000,
      rows: Math.max(1, (step.code ?? "").split("\n").length),
      label: `Script of ${label(step)}`,
    })
    code.dataset.of = stepId
    code.addEventListener("input", () => {
      const now = desk.state().opened
      if (now)
        desk.edit(withStep(now.form, stepId, { code: code.value }), `${stepId} code`)
      code.rows = Math.max(1, code.value.split("\n").length)
    })
    code.addEventListener("blur", () => desk.endEdit())
    return [line, code]
  })
  panel.replaceChildren(...lines)
}
