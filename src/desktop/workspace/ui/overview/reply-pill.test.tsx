// @vitest-environment jsdom
import { MAX_MESSAGE_TEXT_BYTES } from "@nessa/client/internal"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { sampleSecretsGateway, SecretsProvider } from "../../../secrets"
import { setComposerText } from "../../adapters/store/commands"
import { outboxOf, ready } from "../../testing"
import { messageTooLongCopy } from "../failure-copy"
import { ReplyPill, sizeReplyPill } from "./reply-pill"

function field(): HTMLTextAreaElement {
  const textarea = document.createElement("textarea")
  textarea.style.lineHeight = "18px"
  textarea.style.paddingTop = "5px"
  textarea.style.paddingBottom = "5px"
  return textarea
}

describe("sizeReplyPill", () => {
  it("leaves an empty draft at one line and does not read layout", () => {
    const textarea = field()
    textarea.style.height = "48px"
    const style = vi.spyOn(window, "getComputedStyle")
    Object.defineProperty(textarea, "scrollHeight", {
      get() {
        throw new Error("scrollHeight")
      },
    })
    sizeReplyPill(textarea, "")
    expect(style).not.toHaveBeenCalled()
    expect(textarea.style.height).toBe("")
  })

  it("grows a draft up to four lines", () => {
    const textarea = field()
    Object.defineProperty(textarea, "scrollHeight", { value: 40 })
    sizeReplyPill(textarea, "one line more")
    expect(textarea.style.height).toBe("40px")
  })

  it("stops at four lines and then scrolls", () => {
    const textarea = field()
    Object.defineProperty(textarea, "scrollHeight", { value: 400 })
    sizeReplyPill(textarea, "a draft long enough to pass four lines")
    // 18px line, 5px padding each side, four lines: 18 * 4 + 10.
    expect(textarea.style.height).toBe("82px")
  })
})

describe("sending", () => {
  let host: HTMLDivElement
  let root: Root

  beforeEach(() => {
    ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT =
      true
    host = document.createElement("div")
    document.body.append(host)
    root = createRoot(host)
  })

  afterEach(async () => {
    await act(async () => root.unmount())
    host.remove()
  })

  async function pill(text: string) {
    const { store } = await ready()
    const [sessionId] = Object.keys(store.getState().workspace.sessions)
    store.dispatch(setComposerText({ sessionId, text }))
    await act(async () =>
      root.render(
        <Provider store={store}>
          <ReplyPill sessionId={sessionId} agent="Codex" onLeave={() => {}} />
        </Provider>,
      ),
    )
    const press = (keyCode: number) =>
      act(async () => {
        host
          .querySelector("textarea")
          ?.dispatchEvent(
            new KeyboardEvent("keydown", { key: "Enter", keyCode, bubbles: true }),
          )
      })
    const kept = () => store.getState().workspace.composerText[sessionId]?.text
    return { press, kept, sent: () => outboxOf(store, sessionId)?.length ?? 0 }
  }

  it("[SENDFAIL-003|unit|too-long-kept] keeps a reply too long to send, and Send says so", async () => {
    const text = "x".repeat(MAX_MESSAGE_TEXT_BYTES + 1)
    const { press, kept, sent } = await pill(text)
    await press(13)
    expect(sent()).toBe(0)
    expect(kept()).toBe(text)
    const send = host.querySelector<HTMLButtonElement>("[aria-label='Send']")
    expect(send?.disabled).toBe(true)
    expect(send?.dataset.tooltip).toBe(messageTooLongCopy)
  })

  it("[COMPPILL-003|unit|word-confirmed] does not send on the Return that confirms an input method's word", async () => {
    const { press, kept, sent } = await pill("日本")
    await press(229)
    expect(sent()).toBe(0)
    expect(kept()).toBe("日本")
    await press(13)
    expect(sent()).toBe(1)
  })

  it("[NAMEDSECRET-002|test|from-the-overview] asks about a key before it is sent", async () => {
    const { store } = await ready()
    const [sessionId] = Object.keys(store.getState().workspace.sessions)
    const key = `sk-proj-${"aB3dE6gH9jK2mN5pQ8".repeat(2)}`
    store.dispatch(setComposerText({ sessionId, text: `use ${key}` }))
    await act(async () =>
      root.render(
        <Provider store={store}>
          <SecretsProvider value={sampleSecretsGateway()}>
            <ReplyPill sessionId={sessionId} agent="Codex" onLeave={() => {}} />
          </SecretsProvider>
        </Provider>,
      ),
    )
    const press = (on: Element | null, repeat = false) =>
      act(async () => {
        on?.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "Enter",
            repeat,
            bubbles: true,
            cancelable: true,
          }),
        )
      })
    const before = outboxOf(store, sessionId).length
    await press(host.querySelector("textarea"))
    expect(host.querySelector("[data-secret-step]")).not.toBeNull()
    expect(outboxOf(store, sessionId)).toHaveLength(before)
    const held = new KeyboardEvent("keydown", {
      key: "Enter",
      repeat: true,
      bubbles: true,
      cancelable: true,
    })
    await act(async () => {
      host.querySelector("[data-secret-row]")?.dispatchEvent(held)
    })
    expect(held.defaultPrevented).toBe(true)
    const use = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "Use in this chat",
    )
    await act(async () => use?.click())
    expect(host.querySelector("[data-secret-step]")).toBeNull()
    expect(JSON.stringify(store.getState())).not.toContain(key)
    expect(JSON.stringify(store.getState())).toContain("use $OPENAI_API_KEY")
  })
})
