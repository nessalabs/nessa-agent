// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  inFront,
  PanelOwnerScreening,
  useOwnerQuestion,
  type OwnerAnswer,
} from "./owner-ask"
import { textContent, type AnswerOutcome, type OwnerAskView } from "../../conversation"
import { AskCard, type QuestionAsks } from "../../conversation/ask"

const SETTLE_MS = 500

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  vi.useFakeTimers()
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(() => {
  act(() => root.unmount())
  container.remove()
  vi.useRealTimers()
})

const ask: OwnerAskView & { reason: string } = {
  askId: "0123456789abcdef0123456789abcdef",
  question: "Ship it today?",
  choices: [
    { label: "Ship", consequence: "It goes out today." },
    { label: "Wait", consequence: "It waits for Monday." },
  ],
  recommended: 0,
  reason: "Every check passed.",
}

const option = (label: string): HTMLElement => {
  const found = [...container.querySelectorAll<HTMLElement>(".ask-card-option")].find(
    (row) => row.querySelector("b")?.textContent === label,
  )
  if (!found) throw new Error(`no option ${label}`)
  return found
}
const failure = () => container.querySelector('[role="alert"]')?.textContent
const busy = () => container.querySelector("[aria-busy='true']") !== null

let asks: QuestionAsks

function Asked({ shown, submit }: { shown: OwnerAskView; submit: OwnerAnswer }) {
  asks = useOwnerQuestion(shown, submit, { gatewayAvailable: true, drawn: true })
  return (
    <>
      <PanelOwnerScreening ask={shown} />
      <AskCard asks={asks} gatewayAvailable onEnd={() => {}} />
    </>
  )
}

function asking(outcome?: AnswerOutcome) {
  const sent: [string, string][] = []
  const settles: ((outcome: AnswerOutcome) => void)[] = []
  const draw = (shown: OwnerAskView, settled = true) => {
    act(() =>
      root.render(
        <Asked
          shown={shown}
          submit={(askId, label) => {
            sent.push([askId, label])
            return outcome
              ? Promise.resolve(outcome)
              : new Promise((resolve) => settles.push(resolve))
          }}
        />,
      ),
    )
    if (settled) act(() => vi.advanceTimersByTime(SETTLE_MS))
  }
  return { sent, settles, draw }
}

it("[PANELASK-019|test|a-press-answers-once] a press sends its option once, and only after the card settled", async () => {
  const { sent, settles, draw } = asking()
  draw(ask, false)
  act(() => option("Wait").click())
  expect(sent).toEqual([])
  act(() => vi.advanceTimersByTime(SETTLE_MS))
  act(() => option("Wait").click())
  act(() => option("Ship").click())
  expect(sent).toEqual([[ask.askId, "Wait"]])
  expect(busy()).toBe(true)
  expect(option("Wait").getAttribute("aria-pressed")).toBe("true")
  await act(async () => settles[0]?.("sent"))
  expect(busy()).toBe(true)
  expect(container.textContent).not.toContain("Skip")
})

it("[PANELASK-019|test|refused-choice-offered-again] every option is offered again when the gateway did not take the answer", async () => {
  const { sent, settles, draw } = asking()
  draw(ask)
  act(() => option("Wait").click())
  await act(async () => settles[0]?.("failed"))
  expect(failure()).toContain("was not sent")
  expect(busy()).toBe(false)
  act(() => option("Ship").click())
  expect(failure()).toBeUndefined()
  expect(sent.map(([, label]) => label)).toEqual(["Wait", "Ship"])
})

it("[PANELASK-019|test|replaced-decision-starts-clean] a gone decision says so, and nothing of it marks the one that replaced it", async () => {
  const { settles, draw } = asking()
  draw(ask)
  act(() => option("Ship").click())
  await act(async () => settles[0]?.("gone"))
  expect(failure()).toBe("This question is no longer waiting.")
  act(() => option("Ship").click())
  draw({ ...ask, askId: "b".repeat(32) })
  act(() => option("Wait").click())
  await act(async () => settles[1]?.("gone"))
  expect(failure()).toBeUndefined()
  expect(busy()).toBe(true)
})

it("[PANELASK-019|test|each-chat-keeps-its-choice] a choice that did not arrive still says so after another chat's decision was answered", async () => {
  const { settles, draw } = asking()
  draw(ask)
  act(() => option("Wait").click())
  draw({ ...ask, askId: "b".repeat(32) })
  act(() => option("Ship").click())
  await act(async () => settles[0]?.("failed"))
  expect(failure()).toBeUndefined()
  draw(ask)
  expect(failure()).toContain("was not sent")
})

it("[PANELASK-019|test|agent-question-first] the agent's own question, also while it loads, comes before a decision", () => {
  const { draw } = asking()
  draw(ask)
  const decision = asks
  const none: QuestionAsks = { ...decision, front: undefined, field: undefined }
  const loading = { ...none, loading: { message: "Loading", failed: false } }
  const other = { ...decision }
  expect(inFront(none, decision)).toBe(decision)
  expect(inFront(loading, decision)).toBe(loading)
  expect(inFront(other, decision)).toBe(other)
})

it("[PANELASK-019|test|letter-or-own-words] a typed letter picks its option and empties the box, any other words go as a message", () => {
  const { sent, draw } = asking()
  draw(ask)
  const taken = vi.fn()
  expect(asks.say(textContent("Ship it, but after lunch"), taken)).toBe("message")
  expect(taken).not.toHaveBeenCalled()
  let said: string | undefined
  act(() => {
    said = asks.say(textContent("b"), taken)
  })
  expect(said).toBe("taken")
  expect(taken).toHaveBeenCalledOnce()
  expect(sent).toEqual([[ask.askId, "Wait"]])
})

it("[REVIEW-010|unit|path-typed-without-a-window] a choice that picks a folder sends nothing from the panel, and says where to give it", () => {
  const { sent, draw } = asking()
  draw({
    ...ask,
    choices: ask.choices.map((each) =>
      each.label === "Ship" ? { ...each, picks: "folder" as const } : each,
    ),
  })
  act(() => option("Ship").click())
  expect(asks.say(textContent("a"), () => {})).toBe("held")
  expect(sent).toEqual([])
  expect(option("Ship").textContent).toContain("write the folder's path below")
})

it("[CHATVIEW-013|test|recommended-says-why] the recommended option is marked and says why", () => {
  const { draw } = asking()
  draw(ask)
  expect(option("Ship").textContent).toContain("Ship Recommended")
  expect(option("Ship").textContent).toContain(ask.reason)
  expect(option("Wait").textContent).not.toContain("Recommended")
})

it("[DHLP-002|test|panel-screening] shows a question the helper is reading as Screening with nothing to answer, then the card once it is shown", () => {
  const { draw } = asking("sent")
  const render = (shownAtMs?: number) =>
    draw({
      ...ask,
      screeningDeadlineMs: 90,
      ...(shownAtMs === undefined ? {} : { shownAtMs }),
    })
  render()
  expect(container.textContent).toBe("Ship it today?Screening…")
  expect(container.querySelector('[role="status"]')?.textContent).toBe("Screening…")
  expect(container.querySelector("button, input")).toBeNull()
  render(50)
  expect(container.querySelector("[data-owner-ask-screening]")).toBeNull()
  expect(option("Ship")).not.toBeNull()
})
