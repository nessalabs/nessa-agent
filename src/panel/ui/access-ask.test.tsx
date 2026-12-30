// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { PanelAccessAsk } from "./access-ask"
import { AccessApprovalsProvider, createChatApprovals } from "../../conversation"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let container: HTMLDivElement
let root: Root

beforeEach(() => {
  vi.useFakeTimers()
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
  vi.useRealTimers()
  act(() => root.unmount())
  container.remove()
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

const settle = () => act(() => vi.advanceTimersByTimeAsync(500))

const button = (name: string): HTMLButtonElement => {
  const found = [...container.querySelectorAll<HTMLButtonElement>("button")].find(
    (each) => each.textContent === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}

it("[PANELASK-007|test|access-in-the-same-place] raises the access before it answers, and sends Approve only once the chat runs at the access asked for", async () => {
  const steps: string[] = []
  const render = (
    shown: typeof access | undefined,
    { working = false, mode }: { working?: boolean; mode?: "ask" | "full" } = {},
  ) =>
    act(() => {
      root.render(
        <PanelAccessAsk
          agent="Claude"
          drawn
          onEnd={() => {}}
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
  expect(button("Allow").getAttribute("aria-disabled")).toBe("true")
  expect(container.textContent).toContain("once the agent stops")
  render(access, { mode: "ask" })
  await settle()
  await act(async () => button("Allow").click())
  expect(steps).toEqual(["raised full"])
  render(access)
  expect(steps).toEqual(["raised full"])
  await act(async () => render(access, { mode: "full" }))
  expect(steps).toEqual(["raised full", "sent Approve"])
  render(undefined, { mode: "full" })
  expect(container.querySelector("button")).toBeNull()
})

it("sends no Approve when the ask left before the access changed", async () => {
  const steps: string[] = []
  const render = (shown: typeof access | undefined, mode: "ask" | "full") =>
    act(() => {
      root.render(
        <PanelAccessAsk
          agent="Claude"
          drawn
          onEnd={() => {}}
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
  await settle()
  await act(async () => button("Allow").click())
  render(undefined, "ask")
  await act(async () => render(undefined, "full"))
  expect(steps).toEqual([])
})

it("[PANELASK-007|test|access-refused] sends no Approve when the access did not change, and Not now changes nothing", async () => {
  const steps: string[] = []
  act(() => {
    root.render(
      <PanelAccessAsk
        agent="Claude"
        drawn
        onEnd={() => {}}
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
  await settle()
  await act(async () => button("Allow").click())
  expect(steps).toEqual(["raise refused"])
  expect(container.textContent).toContain("Access didn’t change. Press Allow again")
  expect(container.textContent).toContain("It can delete files and go online")
  await settle()
  await act(async () => button("Not now").click())
  expect(steps).toEqual(["raise refused", "sent Not now"])
})

it("[PANELASK-007|test|own-words-for-access] asks in Nessa's words and keeps the agent's words and what changes in Details", async () => {
  await act(async () =>
    root.render(
      <PanelAccessAsk
        agent="Claude"
        drawn
        onEnd={() => {}}
        chat="c0"
        ask={access}
        submit={() => Promise.resolve("sent")}
        raiseAccess={() => Promise.resolve("taken")}
        access="ask"
        working={false}
      />,
    ),
  )
  expect(container.textContent).toContain("Give Claude full access in this chat?")
  expect(container.textContent).not.toContain(access.question)
  await act(async () => button("Details").click())
  for (const words of [access.question, access.reason, ...access.access.grants])
    expect(container.textContent).toContain(words)
})

it("[PANELASK-007|test|warned-before-allow] keeps the warning up, marks full access, and takes no press before it was shown for half a second", async () => {
  const steps: string[] = []
  const render = (working: boolean) =>
    act(async () => {
      root.render(
        <PanelAccessAsk
          agent="Claude"
          drawn
          onEnd={() => {}}
          chat="c0"
          ask={access}
          submit={() => Promise.resolve("sent")}
          raiseAccess={(mode) => {
            steps.push(mode)
            return Promise.resolve("taken")
          }}
          access="ask"
          working={working}
        />,
      )
    })
  await render(true)
  await settle()
  expect(container.querySelector("[data-risky]")).not.toBeNull()
  expect(container.textContent).toContain("It can delete files and go online")
  await render(false)
  await act(async () => button("Allow").click())
  expect(steps).toEqual([])
  await settle()
  await act(async () => button("Allow").click())
  expect(steps).toEqual(["full"])
})

it("[PANELASK-007|test|access-refused] says a request that is gone is gone", async () => {
  await act(async () =>
    root.render(
      <PanelAccessAsk
        agent="Claude"
        drawn
        onEnd={() => {}}
        chat="c0"
        ask={access}
        submit={() => Promise.resolve("gone")}
        raiseAccess={() => Promise.resolve("taken")}
        access="ask"
        working={false}
      />,
    ),
  )
  await settle()
  await act(async () => button("Not now").click())
  expect(container.textContent).toContain("This question is no longer waiting.")
})
