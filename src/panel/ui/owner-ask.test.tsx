// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { PanelOwnerAsk } from "./owner-ask"
import type { AnswerOutcome } from "../../conversation"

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

const ask = {
  askId: "0123456789abcdef0123456789abcdef",
  question: "Ship it today?",
  choices: [
    { label: "Ship", consequence: "It goes out today." },
    { label: "Wait", consequence: "It waits for Monday." },
  ],
  recommended: 0,
  reason: "Every check passed.",
  askedAtMs: 1,
}

const choice = (label: string): HTMLElement => {
  const found = container.querySelector<HTMLElement>(`[data-owner-ask-choice="${label}"]`)
  if (!found) throw new Error(`no choice ${label}`)
  return found
}

it("offers every choice again when the gateway did not take the answer (CHATVIEW-013)", async () => {
  const sent: [string, string][] = []
  let settle!: (outcome: AnswerOutcome) => void
  act(() => {
    root.render(
      <PanelOwnerAsk
        ask={ask}
        submit={(askId, text) => {
          sent.push([askId, text])
          return new Promise((resolve) => (settle = resolve))
        }}
      />,
    )
  })
  const said = container.querySelector("[data-owner-ask-sending]") ?? document.body
  expect(said.textContent).toBe("")
  act(() => choice("Wait").click())
  expect(sent).toEqual([[ask.askId, "Wait"]])
  expect(said.textContent).toBe("Sending Wait")
  expect(container.querySelector("[aria-busy='true']")).not.toBeNull()
  await act(async () => settle("failed"))
  expect(container.querySelector("[data-owner-ask-failure]")?.textContent).toContain(
    "was not sent",
  )
  expect(container.querySelector("[aria-busy='true']")).toBeNull()
  act(() => choice("Ship").click())
  expect(sent).toEqual([
    [ask.askId, "Wait"],
    [ask.askId, "Ship"],
  ])
})

it("says a gone question is gone, and never marks the question that replaced it (CHATVIEW-013)", async () => {
  const settles: ((outcome: AnswerOutcome) => void)[] = []
  const draw = (shown: typeof ask) =>
    act(() =>
      root.render(
        <PanelOwnerAsk
          ask={shown}
          submit={() => new Promise((resolve) => settles.push(resolve))}
        />,
      ),
    )
  const failure = () => container.querySelector("[data-owner-ask-failure]")?.textContent
  draw(ask)
  act(() => choice("Ship").click())
  await act(async () => settles[0]?.("gone"))
  expect(failure()).toBe("This question is no longer waiting.")
  act(() => choice("Ship").click())
  draw({ ...ask, askId: "b".repeat(32) })
  act(() => choice("Wait").click())
  await act(async () => settles[1]?.("gone"))
  expect(failure()).toBeUndefined()
  expect(container.querySelector("[aria-busy='true']")).not.toBeNull()
})

it("[DHLP-002|test|panel-screening] shows a question the helper is reading as Screening with nothing to answer, then the card once it is shown", () => {
  const render = (shownAtMs?: number) =>
    act(() =>
      root.render(
        <PanelOwnerAsk
          ask={{
            ...ask,
            screeningDeadlineMs: 90,
            ...(shownAtMs === undefined ? {} : { shownAtMs }),
          }}
          submit={() => Promise.resolve("sent")}
        />,
      ),
    )
  render()
  expect(container.textContent).toBe("Ship it today?Screening…")
  expect(container.querySelector('[role="status"]')?.textContent).toBe("Screening…")
  expect(container.querySelector("button, input, [data-owner-ask-choice]")).toBeNull()
  render(50)
  expect(container.querySelector("[data-owner-ask-screening]")).toBeNull()
  expect(choice("Ship")).not.toBeNull()
})
