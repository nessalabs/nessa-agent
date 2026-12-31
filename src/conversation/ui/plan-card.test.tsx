// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { AgentPlan, AgentView } from "../model"
import { PlanCard } from "./plan-card"
import { planAnswer } from "./plan-words"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
})

const plan: AgentPlan = {
  version: "turn/1",
  turnId: "turn",
  running: true,
  steps: [
    { text: "Empty the tank", status: "done" },
    { text: "Run the pump", status: "in_progress" },
    { text: "Rinse", status: "pending" },
  ],
}
const draw = (shown: AgentPlan | undefined) =>
  act(() => root.render(<PlanCard plan={shown} />))
const toggle = () => act(() => container.querySelector("button")?.click())

it("shows the step at work, and every step on request (CHATVIEW-012)", () => {
  draw(plan)
  expect(container.textContent).toContain("Step 2 of 3")
  expect(container.textContent).toContain("Run the pump")
  expect(container.textContent).not.toContain("Rinse")
  expect(
    container.querySelector("[role=progressbar]")?.getAttribute("aria-valuenow"),
  ).toBe("1")
  toggle()
  expect(container.querySelectorAll("ol > li")).toHaveLength(3)
  toggle()
  expect(container.querySelector("ol")).toBeNull()
})

it("becomes a small card once it is over, and keeps an open list open (CHATVIEW-012)", () => {
  draw(plan)
  const over = {
    ...plan,
    running: false,
    steps: plan.steps.map((step) => ({ ...step, status: "done" as const })),
  }
  draw(over)
  expect(container.querySelector("[data-plan-state=over]")?.textContent).toContain(
    "All 3 steps done",
  )
  expect(container.querySelector("[role=progressbar]")).toBeNull()
  toggle()
  expect(container.querySelectorAll("ol > li")).toHaveLength(3)
})

it("draws nothing without a plan or its steps (CHATVIEW-012)", () => {
  draw(undefined)
  expect(container.childElementCount).toBe(0)
  draw({ ...plan, steps: [] })
  expect(container.childElementCount).toBe(0)
})

it("keeps keyboard focus on its button when the card changes shape (CHATVIEW-012)", () => {
  const over = { ...plan, running: false }
  const held = () => container.ownerDocument.activeElement
  draw(plan)
  container.querySelector("button")?.focus()
  draw(over)
  expect(held()).toBe(container.querySelector("button"))
  toggle()
  expect(held()?.textContent).toBe("Hide")
  toggle()
  expect(held()?.textContent).toBe("Show all")
  const field = container.ownerDocument.body.appendChild(document.createElement("input"))
  draw({ ...plan, steps: plan.steps.slice(0, 1) })
  expect(container.querySelector("button")).toBeNull()
  field.focus()
  draw(over)
  expect(held()).toBe(field)
  field.remove()
})

const rate: AgentView = {
  viewId: "rate",
  version: "1.0",
  state: "open",
  kind: "figure",
  figure: {
    value: "3.7%",
    label: "US annual inflation",
    period: "November 2026",
    source: "Bureau of Labor Statistics",
  },
  fallback: "US annual inflation: 3.7%",
}
const finished: AgentPlan = {
  ...plan,
  steps: plan.steps.map((step) => ({ ...step, status: "done" as const })),
}
const drawWith = (shown: AgentPlan, views: AgentView[]) =>
  act(() => root.render(<PlanCard plan={shown} answer={planAnswer(shown, views)} />))

it("turns into the number the turn showed once every step is done (CHATVIEW-032)", () => {
  drawWith(plan, [rate])
  expect(container.textContent).not.toContain("3.7%")
  drawWith(finished, [rate])
  const card = container.querySelector("[data-plan-state=answered]")
  expect(card?.getAttribute("aria-label")).toBe("US annual inflation")
  expect(card?.textContent).toContain("3.7%")
  expect(card?.textContent).toContain("November 2026 · Bureau of Labor Statistics")
  expect(card?.textContent).not.toContain("All 3 steps done")
  toggle()
  expect(container.querySelectorAll("ol > li")).toHaveLength(3)
  expect(card?.textContent).toContain("3.7%")
})

it("keeps the first number, and none for a plan that failed (CHATVIEW-032)", () => {
  const second = { ...rate, viewId: "second" }
  expect(planAnswer(finished, [rate, second])?.viewId).toBe("rate")
  expect(planAnswer(undefined, [rate])).toBeUndefined()
  expect(planAnswer({ ...finished, steps: [] }, [rate])).toBeUndefined()
  const failed = [
    ...finished.steps.slice(1),
    { text: "Rinse", status: "failed" as const },
  ]
  expect(planAnswer({ ...finished, steps: failed }, [rate])).toBeUndefined()
})
