// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { Provider } from "react-redux"
import { ClipboardProvider } from "../../../../conversation"
import { createToasts, Toaster, ToastsProvider } from "../../../toasts"
import { inputId, replyId } from "../../model/message-turn"
import type { TurnMessage } from "../../model/transcript"
import { fakeSource, testStore } from "../../testing"
import { Message } from "./message"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const message = (
  role: "user" | "agent",
  more: Partial<TurnMessage> = {},
): TurnMessage => ({
  id: role === "user" ? inputId("t1") : replyId("t1"),
  role,
  at: 1,
  turn: 1,
  parts: [{ kind: "text", text: "words" }],
  ...more,
})

async function shown(
  value: TurnMessage,
  write: (text: string) => Promise<void> = async () => {},
  linkable = true,
) {
  await act(async () =>
    root.render(
      <Provider store={testStore(fakeSource())}>
        <ToastsProvider toasts={createToasts({ now: () => 0, after: () => () => {} })}>
          <ClipboardProvider write={write}>
            <Message sessionId="b" message={value} isNew={false} linkable={linkable} />
            <Toaster />
          </ClipboardProvider>
        </ToastsProvider>
      </Provider>,
    ),
  )
  return host.querySelector<HTMLButtonElement>("[data-copy-message-link]")
}

describe("[THREAD-020|test|copies-a-message-link] the copy icon beside a message", () => {
  it.each([
    ["user", "nessa://session/b/turn/t1"],
    ["agent", "nessa://session/b/turn/t1/reply"],
  ] as const)(
    "copies the address of a message by %s and says so",
    async (role, address) => {
      const write = vi.fn(async (_text: string) => {})
      const button = await shown(message(role), write)
      expect(button?.getAttribute("aria-label")).toBe("Copy link to message")
      await act(async () => button?.click())
      expect(write.mock.calls).toEqual([[address]])
      expect(button?.getAttribute("aria-label")).toBe("Copied")
      expect(host.querySelector("[role=status]")?.textContent).toBe("Link copied")
    },
  )

  it("says when the copy was refused", async () => {
    const button = await shown(message("user"), async () => {
      throw new Error("refused")
    })
    await act(async () => button?.click())
    expect(button?.getAttribute("aria-label")).toBe("Couldn’t copy")
    expect(document.body.textContent).toContain("Couldn’t copy the link")
  })

  it("is left out where there is no address to give yet, or no chat to read", async () => {
    expect(await shown(message("agent", { working: true }))).toBeNull()
    expect(await shown(message("user", { turn: undefined }))).toBeNull()
    expect(await shown(message("user", { delivery: { state: "sending" } }))).toBeNull()
    expect(await shown(message("user"), undefined, false)).toBeNull()
  })
})
