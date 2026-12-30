// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { act } from "react"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { permissionTargetConversation } from "@nessa/client/internal"

import type { AgentFeatures, Conversation } from "../model"
import type { PermissionAsk } from "../model/permission-ask"
import { SETTLE_MS } from "../model/panel-asks"
import { ClockProvider } from "../../clock"
import type { PermissionAsks } from "./use-permission-asks"

const dispatch = vi.fn()
vi.mock("../adapters/store/hooks", () => ({ useConversationDispatch: () => dispatch }))
vi.mock("../adapters/store/slice", () => ({
  controlConversation: (request: unknown) => ({ type: "control", request }),
  refollowConversation: (id: string) => ({ type: "refollow", id }),
}))

const { PermissionQuestion } = await import("./permission-question")
const { usePermissionAsks } = await import("./use-permission-asks")

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const agentFeatures: AgentFeatures = {
  permissionDenial: "unknown",
  nativeHookSuppression: "unknown",
  compactionReporting: "unsupported_not_implemented",
  modelSwitchReporting: "unsupported_not_implemented",
  permissionDeferral: "unsupported_not_implemented",
  elicitationForwarding: "unknown",
  preToolPolicy: "unsupported_not_implemented",
  policyEndTurn: "unsupported",
  policyCloseSession: "unsupported",
  incomingElicitation: "unsupported",
  nativeHooks: "off",
}

const command = (id: string, more: Partial<PermissionAsk> = {}): PermissionAsk => ({
  reviewId: id.repeat(32),
  turnId: "run",
  permissionId: id,
  toolId: id,
  title: "Run",
  toolName: "Bash",
  argumentsJson: JSON.stringify({ command: `echo ${id}` }),
  options: [
    { id: `allow-${id}`, label: "Allow", effect: "allow", remembers: false },
    { id: `deny-${id}`, label: "Deny", effect: "deny", remembers: false },
  ],
  origin: { kind: "harness" },
  ask: "tool",
  ...more,
})

function chat(
  permissions: PermissionAsk[],
  reviewsWaiting: NonNullable<Conversation["remote"]>["reviewsWaiting"] = [],
): Conversation {
  return {
    id: "conversation",
    title: "Questions",
    phase: "idle",
    draft: [],
    turns: [],
    serverConversationId: "captured",
    remote: {
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask first." }],
      artifacts: [],
      notes: [],
      questions: [],
      running: true,
      reviewsWaiting,
      questionsWaiting: [],
      permissions,
      tools: [],
      pending: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: false,
        agentFeatures,
      },
      lifecycle: { phase: "attached" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

let host: HTMLDivElement
let root: Root
let time = 1_700_000_000_000
let asks: PermissionAsks
const ended = vi.fn()

function Asked({
  conversation,
  drawn,
  online,
}: {
  conversation: Conversation
  drawn: boolean
  online: boolean
}) {
  asks = usePermissionAsks(conversation, { gatewayAvailable: online, drawn })
  return (
    <PermissionQuestion
      asks={asks}
      agent="Claude"
      gatewayAvailable={online}
      onEnd={ended}
    />
  )
}

const show = (conversation: Conversation, { drawn = true, online = true } = {}) =>
  act(async () => {
    root.render(
      <ClockProvider now={() => time} elapsed={() => time}>
        <Asked conversation={conversation} drawn={drawn} online={online} />
      </ClockProvider>,
    )
  })
const pass = (ms: number) =>
  act(async () => {
    time += ms
    await vi.advanceTimersByTimeAsync(ms)
  })
const button = (label: string) =>
  [...host.querySelectorAll("button")].find(
    (each) => each.textContent === label || each.getAttribute("aria-label") === label,
  )
const press = (label: string) => act(async () => button(label)?.click())
const given = () =>
  dispatch.mock.calls.flatMap(([action]) =>
    action.type === "control"
      ? action.request.control.answers.map(
          (answer: { target: { permissionId: string }; optionId?: string }) => [
            answer.target.permissionId,
            answer.optionId,
          ],
        )
      : [],
  )

beforeEach(() => {
  dispatch.mockClear()
  ended.mockClear()
  vi.useFakeTimers()
  time = 1_700_000_000_000
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.useRealTimers()
})

it("[PANELASK-002|test|press-too-soon] a press that lands as the question appears answers nothing", async () => {
  await show(chat([command("a")]))
  await press("Allow")
  await pass(SETTLE_MS - 1)
  await press("Not now")
  expect(given()).toEqual([])
  expect(button("Allow")?.getAttribute("aria-disabled")).toBe("true")
  await pass(1)
  expect(button("Allow")?.getAttribute("aria-disabled")).toBe("false")
  await press("Allow")
  expect(given()).toEqual([["a", "allow-a"]])
  const [action] = dispatch.mock.calls[0] ?? []
  expect(permissionTargetConversation(action.request.control.answers[0].target)).toBe(
    "captured",
  )
})

it("[PANELASK-002|test|next-one-needs-its-own-press] the question that follows needs its own press", async () => {
  await show(chat([command("a"), command("b")]))
  await pass(SETTLE_MS)
  expect(host.textContent).toContain("1 of 2")
  await press("Allow")
  await show(chat([command("b")]))
  await press("Allow")
  expect(host.textContent).toContain("echo b")
  expect(given()).toEqual([["a", "allow-a"]])
  await pass(SETTLE_MS)
  await press("Allow")
  expect(given()).toEqual([
    ["a", "allow-a"],
    ["b", "allow-b"],
  ])
})

it("[PANELASK-002|test|hidden-does-not-count] a question behind another tab has not been seen", async () => {
  await show(chat([command("a")]), { drawn: false })
  await pass(5_000)
  await show(chat([command("a")]))
  await press("Allow")
  expect(given()).toEqual([])
  await pass(SETTLE_MS)
  await press("Allow")
  expect(given()).toEqual([["a", "allow-a"]])
})

it("[PANELASK-001|test|a-new-question-waits-its-turn] a newer question does not push the one being read away", async () => {
  await show(chat([command("a")]))
  await pass(SETTLE_MS)
  await show(chat([command("b"), command("a")]))
  expect(host.textContent).toContain("echo a")
  await press("Allow")
  expect(given()).toEqual([["a", "allow-a"]])
})

it("[PANELASK-002|test|allow-all-names-what-it-covers] Allow all answers the questions its list shows", async () => {
  await show(chat([command("a"), command("b")]))
  await pass(SETTLE_MS)
  await press("More choices")
  expect(host.querySelector("ul")?.textContent).toContain("echo a")
  expect(host.querySelector("ul")?.textContent).toContain("echo b")
  await show(chat([command("a"), command("b"), command("c")]))
  expect(host.querySelector("ul")?.textContent).not.toContain("echo c")
  await press("Allow these 2")
  expect(ended).toHaveBeenCalledOnce()
  expect(given()).toEqual([
    ["a", "allow-a"],
    ["b", "allow-b"],
  ])
})

it("[PANELASK-005|test|words-turn-down] typed words turn down every question that waits", async () => {
  await show(chat([command("a"), command("b", { options: [] })]))
  expect(asks.turnDown()).toEqual([])
  await pass(SETTLE_MS)
  expect(
    asks.turnDown().map(({ target, optionId }) => [target.permissionId, optionId]),
  ).toEqual([
    ["a", "deny-a"],
    ["b", undefined],
  ])
})

it("[PANELASK-006|test|loading-and-failed] offers no answer before the question has loaded, and offers trying again", async () => {
  const waiting = (failed: boolean) => [
    { reviewId: "f".repeat(32), toolName: "Bash", failed },
  ]
  await show(chat([], waiting(false)))
  expect(host.textContent).toBe("Loading this question")
  await show(chat([], waiting(true)))
  expect(host.textContent).toBe("Couldn’t load this questionTry again")
  await press("Try again")
  expect(dispatch).toHaveBeenCalledWith({ type: "refollow", id: "conversation" })
  await show(chat([]))
  expect(host.textContent).toBe("")
})

it("[PANELASK-006|test|last-minute] says when the last minute has begun and what happens then", async () => {
  const deadline = {
    waitMs: 300_000,
    dueAtMs: time + 90_000,
    effect: "deny" as const,
    reason: "No human answered in time.",
    stopsTurn: false,
  }
  await show(chat([command("a", { deadline })]))
  expect(host.textContent).not.toContain("min left")
  await press("Details")
  expect(host.textContent).toContain(
    "If nobody answers within 2 minutes, this is denied automatically.",
  )
  await pass(31_000)
  expect(host.textContent).toContain("1 min left")
})

it("[PANELASK-006|test|no-answer-offline] keeps the answers off while the gateway is away or one is on its way", async () => {
  await show(chat([command("a")]), { online: false })
  await pass(SETTLE_MS)
  await press("Allow")
  await show({ ...chat([command("a")]), controlPending: true })
  await press("Allow")
  expect(given()).toEqual([])
})

it("[PANELASK-006|test|focus-goes-back] gives focus back to the message box when the last question goes", async () => {
  await show(chat([command("a")]))
  await pass(SETTLE_MS)
  button("Allow")?.focus()
  expect(ended).not.toHaveBeenCalled()
  await show(chat([]))
  expect(ended).toHaveBeenCalledOnce()
})

it("[PANELASK-002|test|a-held-key] a held Return key does not press again", async () => {
  await show(chat([command("a")]))
  const key = (repeat: boolean) => {
    const event = new KeyboardEvent("keydown", {
      key: "Enter",
      repeat,
      bubbles: true,
      cancelable: true,
    })
    button("Allow")?.dispatchEvent(event)
    return event.defaultPrevented
  }
  expect(key(true)).toBe(true)
  expect(key(false)).toBe(false)
})
