// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

import { conversation, type AgentView, type UserTurn } from "../model"

const dispatch = vi.fn()
vi.mock("../adapters/store/hooks", () => ({ useConversationDispatch: () => dispatch }))
vi.mock("../adapters/store/slice", () => ({ sendDraft: (input: unknown) => input }))

const { ConversationViews } = await import("./conversation-views")
const { OpenNessa } = await import("./open-nessa")

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const view: AgentView = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "2.0",
  state: "open",
  kind: "message",
  message: { to: "Mia", text: "Running late." },
  actions: [
    { id: "send", label: "Send", answer: "Send it." },
    { id: "shorter", label: "Shorter", answer: "Make it shorter." },
  ],
  fallback: "A message to Mia is ready.",
}
const press = { viewId: view.viewId, version: "2.0", action: "send" }

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  dispatch.mockReset()
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

function show(shown: AgentView, sent?: Partial<UserTurn>, gatewayAvailable = true) {
  const turns: UserTurn[] = sent
    ? [{ id: "1", from: "user", content: [], receipt: "sending", press, ...sent }]
    : []
  act(() =>
    root.render(
      <ConversationViews
        conversation={{ ...conversation("tab"), turns }}
        views={[shown]}
        gatewayAvailable={gatewayAvailable}
      />,
    ),
  )
}
const buttons = () => [...host.querySelectorAll("button")]
const pressable = () => buttons().filter((button) => !button.disabled).length

it("sends the button's answer as a message that names the card it was on (CHATVIEW-008)", () => {
  show(view)
  act(() =>
    buttons()
      .find((button) => button.textContent === "Send")
      ?.click(),
  )
  expect(dispatch).toHaveBeenCalledExactlyOnceWith({
    id: "tab",
    content: [{ type: "text", text: "Send it." }],
    press,
    besideDraft: true,
    connected: true,
  })
})

it("holds the buttons while a press on this version is on its way (CHATVIEW-008)", () => {
  show(view, {})
  expect(pressable()).toBe(0)
  show(view, { receipt: "unknown" })
  expect(pressable()).toBe(0)
  show(view, { receipt: "failed" })
  expect(pressable()).toBe(2)
  show({ ...view, version: "3.0" }, {})
  expect(pressable()).toBe(2)
  show(view, undefined, false)
  expect(pressable()).toBe(0)
})

it("becomes a small card without buttons once answered or ended (CHATVIEW-007)", () => {
  show({ ...view, state: "answered", pressed: "shorter" })
  expect(buttons()).toEqual([])
  expect(host.textContent).toContain("Message to Mia")
  expect(host.textContent).toContain("You chose Shorter")
  show({ ...view, state: "ended" })
  expect(buttons()).toEqual([])
  expect(host.textContent).toContain("Running late.")
})

const keyAsk: AgentView = {
  ...view,
  kind: "key",
  message: undefined,
  key: { name: "STRIPE_SECRET_KEY", service: "Stripe", why: "to take payments" },
  actions: [
    { id: "ready", label: "It is ready", answer: "$STRIPE_SECRET_KEY is ready." },
    { id: "not_now", label: "Not now", answer: "Not now." },
  ],
}

it("[CHATSECRET-007|test|panel-opens-nessa] shows what is asked for without a field and opens Nessa", () => {
  const open = vi.fn()
  act(() =>
    root.render(
      <OpenNessa value={open}>
        <ConversationViews
          conversation={conversation("tab")}
          views={[keyAsk]}
          gatewayAvailable
        />
      </OpenNessa>,
    ),
  )
  expect(host.textContent).toContain("Stripe key")
  expect(host.querySelector("input")).toBeNull()
  const [later, give] = buttons()
  act(() => give?.click())
  expect(open).toHaveBeenCalledOnce()
  expect(dispatch).not.toHaveBeenCalled()
  act(() => later?.click())
  expect(dispatch.mock.lastCall?.[0].press).toEqual({ ...press, action: "not_now" })
})

it("[CHATSECRET-007|test|words-only] is words only where Nessa can't be opened", () => {
  show(keyAsk)
  expect(host.textContent).toContain("STRIPE_SECRET_KEY")
  expect(host.querySelector("button, input")).toBeNull()
})
