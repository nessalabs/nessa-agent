// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { PanelOwnerAsk } from "./owner-ask"
import type { AnswerOutcome } from "../../conversation"
import { AccessApprovalsProvider, createChatApprovals } from "../../conversation"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  container = document.createElement("div")
  document.body.append(container)
  const raw = createRoot(container)
  const approvals = createChatApprovals()
  root = {
    render(node) {
      raw.render(
        <AccessApprovalsProvider approvals={approvals}>{node}</AccessApprovalsProvider>,
      )
    },
    unmount() {
      raw.unmount()
    },
  }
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

it("offers every choice again when the gateway did not take the answer", async () => {
  const sent: [string, string][] = []
  let settle!: (outcome: AnswerOutcome) => void
  act(() => {
    root.render(
      <PanelOwnerAsk
        chat="c0"
        ask={ask}
        submit={(askId, text) => {
          sent.push([askId, text])
          return new Promise((resolve) => (settle = resolve))
        }}
        raiseAccess={() => Promise.resolve("taken")}
        access="ask"
        working={false}
      />,
    )
  })
  act(() => choice("Wait").click())
  expect(sent).toEqual([[ask.askId, "Wait"]])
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

it("says a gone question is gone, and never marks the question that replaced it", async () => {
  const settles: ((outcome: AnswerOutcome) => void)[] = []
  const draw = (shown: typeof ask) =>
    act(() =>
      root.render(
        <PanelOwnerAsk
          chat="c0"
          ask={shown}
          submit={() => new Promise((resolve) => settles.push(resolve))}
          raiseAccess={() => Promise.resolve("taken")}
          access="ask"
          working={false}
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

const access = {
  askId: "fedcba9876543210fedcba9876543210",
  question: "Allow full access in this chat?",
  choices: [
    { label: "Approve", consequence: "Raises this chat to Full access." },
    { label: "Not now", consequence: "Keeps this chat's access as it is." },
  ],
  recommended: 1,
  reason: "The toolchain installs outside the project.",
  askedAtMs: 1,
  access: {
    mode: "full" as const,
    grants: [
      "Agents in this chat can run any command",
      "They won't ask you before they act",
      "You can undo this from Access, under the message box",
    ],
  },
}

const button = (name: string): HTMLButtonElement => {
  const found = [...container.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

it("sends Approve only once the chat runs at the access asked for", async () => {
  const steps: string[] = []
  const render = (
    shown: typeof access | undefined,
    { working = false, mode }: { working?: boolean; mode?: "ask" | "full" } = {},
  ) =>
    act(() => {
      root.render(
        <PanelOwnerAsk
          chat="c0"
          ask={shown}
          submit={(askId, text) => {
            expect(askId).toBe(access.askId)
            steps.push(`sent ${text}`)
            return Promise.resolve("sent")
          }}
          raiseAccess={(raised) => {
            steps.push(`raised ${raised}`)
            return Promise.resolve("taken")
          }}
          access={mode}
          working={working}
        />,
      )
    })
  render(access, { working: true, mode: "ask" })
  expect(container.querySelector("[data-access-request='full']")).not.toBeNull()
  expect(button("Approve").getAttribute("aria-disabled")).toBe("true")
  expect(container.textContent).toContain("once the agent stops")
  render(access, { mode: "ask" })
  expect(container.querySelector("[data-slot=access-request-grants]")).toBeNull()
  await act(async () => button("Approve").click())
  expect(steps).toEqual(["raised full"])
  render(access)
  expect(steps).toEqual(["raised full"])
  await act(async () => render(access, { mode: "full" }))
  expect(steps).toEqual(["raised full", "sent Approve"])
  render(undefined, { mode: "full" })
  const grants = [...container.querySelectorAll("[data-slot=access-request-grants] li")]
  expect(grants.map((item) => item.textContent)).toEqual(access.access.grants)
  expect(container.querySelector("button")).toBeNull()
})

it("sends no Approve when the ask left before the access changed", async () => {
  const steps: string[] = []
  const render = (shown: typeof access | undefined, mode: "ask" | "full") =>
    act(() => {
      root.render(
        <PanelOwnerAsk
          chat="c0"
          ask={shown}
          submit={(askId, text) => {
            expect(askId).toBe(access.askId)
            steps.push(`sent ${text}`)
            return Promise.resolve("sent")
          }}
          raiseAccess={() => Promise.resolve("taken")}
          access={mode}
          working={false}
        />,
      )
    })
  render(access, "ask")
  await act(async () => button("Approve").click())
  render(undefined, "ask")
  await act(async () => render(undefined, "full"))
  expect(steps).toEqual([])
})

it("sends no Approve when the access did not change, and Not now changes nothing", async () => {
  const steps: string[] = []
  act(() => {
    root.render(
      <PanelOwnerAsk
        chat="c0"
        ask={access}
        submit={(askId, text) => {
          expect(askId).toBe(access.askId)
          steps.push(`sent ${text}`)
          return Promise.resolve("sent")
        }}
        raiseAccess={() => {
          steps.push("raise refused")
          return Promise.resolve("refused")
        }}
        access="ask"
        working={false}
      />,
    )
  })
  await act(async () => button("Approve").click())
  expect(steps).toEqual(["raise refused"])
  expect(container.textContent).toContain("Access didn’t change.")
  await act(async () => button("Not now").click())
  expect(steps).toEqual(["raise refused", "sent Not now"])
})

it("[DHLP-002|test|panel-screening] shows a question the helper is reading as Screening with nothing to answer, then the card once it is shown", () => {
  const render = (shownAtMs?: number) =>
    act(() =>
      root.render(
        <PanelOwnerAsk
          chat="c0"
          ask={{
            ...ask,
            screeningDeadlineMs: 90,
            ...(shownAtMs === undefined ? {} : { shownAtMs }),
          }}
          submit={() => Promise.resolve("sent")}
          raiseAccess={() => Promise.resolve("taken")}
          access="ask"
          working={false}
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
