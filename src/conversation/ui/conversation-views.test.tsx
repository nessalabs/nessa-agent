// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

import { conversation, type AgentView, type UserTurn } from "../model"

const dispatch = vi.fn()
vi.mock("../adapters/store/hooks", () => ({ useConversationDispatch: () => dispatch }))
vi.mock("../adapters/store/slice", () => ({ sendDraft: (input: unknown) => input }))

const { ConversationViews } = await import("./conversation-views")
const { MessageEditsProvider } = await import("./message-edits")
const { createMessageEdits } = await import("../application/message-edits")
const { PeopleProvider } = await import("./use-recipient")
const { createPeople } = await import("../application/people")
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
let edits = createMessageEdits()
const message = "5b0c0d6e-0000-4000-8000-000000000001"
beforeEach(() => {
  dispatch.mockReset()
  edits = createMessageEdits(() => message)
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
      <MessageEditsProvider value={edits}>
        <ConversationViews
          conversation={{ ...conversation("tab"), turns }}
          views={[shown]}
          gatewayAvailable={gatewayAvailable}
        />
      </MessageEditsProvider>,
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
    executionId: message,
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

it("keeps whose number it is once answered, and the first letter when the picture is broken (CHATVIEW-042)", async () => {
  const picture = "data:image/png;base64,Y2F0"
  const people = createPeople(async () => ({
    names: ["Mia Chen"],
    complete: true,
    picture,
  }))
  const message = { to: "M.", address: "+16045550142", text: "Running late." }
  const shown: AgentView = { ...view, message, state: "answered", pressed: "send" }
  await act(async () =>
    root.render(
      <PeopleProvider value={people}>
        <ConversationViews
          conversation={conversation("tab")}
          views={[shown]}
          gatewayAvailable
        />
      </PeopleProvider>,
    ),
  )
  expect(host.textContent).toContain("Message to Mia Chen")
  expect(host.textContent).toContain("+1 (604) 555-0142")
  expect(host.textContent).toContain("You chose Send")
  const drawn = host.querySelector("img")
  expect(drawn?.getAttribute("src")).toBe(picture)
  act(() => void drawn?.dispatchEvent(new Event("error")))
  expect(host.querySelector("img")).toBeNull()
  expect(host.querySelector(".message-card-tile")?.textContent).toBe("M")
  expect(host.querySelector(".message-card-app")).toBeNull()
})

const field = () => host.querySelector("textarea")
const type = (text: string) =>
  act(() => {
    const element = field()
    if (!element) throw new Error("the card has no field")
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(
      element,
      text,
    )
    element.dispatchEvent(new Event("input", { bubbles: true }))
  })
const undoable = () =>
  buttons().some(({ ariaLabel, disabled }) => ariaLabel === "Undo changes" && !disabled)
const click = (label: string) =>
  act(async () =>
    buttons()
      .find((button) => button.textContent === label)
      ?.click(),
  )

it("sends the words that were on the card and shows them once answered (CHATVIEW-017)", async () => {
  show(view)
  type("Late, sorry. ")
  expect(undoable()).toBe(true)
  await click("Send")
  expect(dispatch).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({ press: { ...press, words: "Late, sorry." } }),
  )
  show(view, { turnId: message, receipt: "accepted" })
  expect(undoable()).toBe(false)
  show({ ...view, state: "answered", pressed: "send", words: "Late, sorry." })
  expect(host.textContent).toContain("You chose Send: “Late, sorry.”")
  show({ ...view, version: "3.0", words: "Late, sorry." })
  expect(field()?.value).toBe("Late, sorry.")
  expect(undoable()).toBe(false)
})

it("keeps typing through a refusal, a new message and leaving the chat (CHATVIEW-018)", async () => {
  show(view)
  type("Late, sorry.")
  await click("Send")
  const changed = {
    ...view,
    version: "3.0",
    message: { to: "Mia", text: "Ten minutes!" },
  }
  act(() => root.render(null))
  show(changed, { turnId: message, receipt: "failed" })
  expect(field()?.value).toBe("Late, sorry.")
  expect(host.textContent).toContain("The message changed")
  await click("Use the new one")
  expect(field()?.value).toBe("Ten minutes!")
  expect(pressable()).toBe(2)
})

it("lets sent words go once their message turns up after a lost answer (CHATVIEW-018)", async () => {
  show(view)
  type("Late, sorry.")
  await click("Send")
  show(view, { turnId: message, receipt: "unknown" })
  expect(field()?.value).toBe("Late, sorry.")
  show(
    { ...view, version: "3.0", message: { to: "Mia", text: "Ten minutes!" } },
    { turnId: message, receipt: "delivered" },
  )
  expect(field()?.value).toBe("Ten minutes!")
  expect(host.textContent).not.toContain("The message changed")
})

it("does not let an empty message or one on its way be changed or sent (CHATVIEW-018)", () => {
  show(view)
  type("  ")
  expect(pressable()).toBe(1)
  type("é".repeat(4_001))
  expect(pressable()).toBe(1)
  expect(host.textContent).toContain("too long to send")
  type("é".repeat(4_000))
  expect(host.textContent).not.toContain("too long to send")
  show(view, {})
  expect(field()?.readOnly).toBe(true)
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
