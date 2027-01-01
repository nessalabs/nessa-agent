// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { createMessageEdits } from "../application/message-edits"
import { createSendings } from "../application/sendings"
import type { AgentView } from "../model/agent-view"
import type { SendingEnded, Text } from "../model/sending"
import { AgentViewCard } from "./agent-view"
import { MessageEditsProvider } from "./message-edits"
import { SendingsProvider } from "./use-sending"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const view: AgentView = {
  viewId: "view",
  version: "1.0",
  state: "open",
  kind: "message",
  message: { to: "Mia", text: "Running late!", address: "+16045550142" },
  actions: [
    { id: "send", label: "Send", answer: "Sent.", sends: true },
    { id: "cancel", label: "Cancel", answer: "Don’t send it." },
  ],
  fallback: "A message to Mia.",
}

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

async function shown(ends: (text: Text) => Promise<SendingEnded>) {
  const onPress = vi.fn()
  const sendings = createSendings(ends)
  const edits = createMessageEdits()
  const card = (view: AgentView) => (
    <MessageEditsProvider value={edits}>
      <SendingsProvider value={sendings}>
        <AgentViewCard
          view={view}
          sessionId="session"
          onPress={onPress}
          onTimer={async () => {}}
        />
      </SendingsProvider>
    </MessageEditsProvider>
  )
  const becomes = (view: AgentView) => act(async () => root.render(card(view)))
  await becomes(view)
  return { onPress, becomes }
}

const press = (name: string) =>
  act(async () =>
    [...host.querySelectorAll("button")]
      .find((button) => button.textContent === name)
      ?.click(),
  )
const words = () => host.querySelector("textarea") as HTMLTextAreaElement
const type = (text: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(
      words(),
      text,
    )
    words().dispatchEvent(new Event("input", { bubbles: true }))
  })

it("[CHATVIEW-044|test|words-shown] sends the words and the number shown, and tells the agent only then", async () => {
  const send = vi
    .fn<(text: Text) => Promise<SendingEnded>>()
    .mockResolvedValueOnce({ kind: "notSent", why: "refused" })
    .mockResolvedValueOnce({ kind: "sent", text: "Ten minutes!" })
  const { onPress, becomes } = await shown(send)
  await type(" Ten minutes! ")
  await press("Send")
  expect(host.textContent).toMatch(/Not sent\. Allow Automation/)
  expect(words().value).toBe(" Ten minutes! ")
  expect(onPress).not.toHaveBeenCalled()

  await press("Send")
  expect(onPress).toHaveBeenCalledTimes(1)
  expect(send).toHaveBeenLastCalledWith({
    sessionId: "session",
    viewId: "view",
    version: "1.0",
    text: "Ten minutes!",
  })
  expect(onPress.mock.calls[0]?.[2]).toBe("Ten minutes!")
  expect(words().readOnly).toBe(true)
  expect(host.textContent).toContain("Sent. It won’t go out again.")
  await press("Cancel")
  expect(onPress).toHaveBeenCalledTimes(1)
  await becomes({ ...view, state: "answered", pressed: "send", words: "Ten minutes!" })
  expect(host.querySelector(".message-card-app")).not.toBeNull()
  expect(host.textContent).toMatch(/Mia ?Sent.*Ten minutes!$/)
})

it("[CHATVIEW-044|test|one-record] tells the agent the words that went out before, not the ones shown now", async () => {
  const { onPress } = await shown(async () => ({ kind: "sent", text: "Ten minutes!" }))
  await press("Send")
  expect(onPress.mock.calls[0]?.[2]).toBe("Ten minutes!")
})

it("[CHATVIEW-044|test|words-shown] sends nothing for any other button", async () => {
  const send = vi.fn()
  const { onPress, becomes } = await shown(send)
  await press("Cancel")
  expect(onPress).toHaveBeenCalledTimes(1)
  expect(send).not.toHaveBeenCalled()
  for (const state of ["answered", "ended"] as const) {
    await becomes({ ...view, state, pressed: "cancel" })
    expect(host.textContent).toMatch(/Message to Mia.*Not sent$/)
  }
})

it.each([
  ["empty", "  "],
  ["without a letter", "\u001b"],
  ["too long", "a".repeat(4001)],
])(
  "[CHATVIEW-044|test|words-shown] can be cancelled while its words are %s",
  async (_, typed) => {
    const { onPress } = await shown(vi.fn())
    await type(typed)
    await press("Send")
    expect(onPress).not.toHaveBeenCalled()
    await press("Cancel")
    expect(onPress).toHaveBeenCalledTimes(1)
    expect(onPress.mock.calls[0]?.[2]).toBeUndefined()
  },
)
