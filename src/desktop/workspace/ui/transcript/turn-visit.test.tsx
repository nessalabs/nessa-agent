// @vitest-environment jsdom
import { act, createRef, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { ClockProvider } from "../../../../clock"
import { LimitsContext } from "../../../settings/ui/teams-context"
import { noLimits } from "../../../settings/ui/use-limits"
import {
  followWorkspace,
  loadWorkspace,
  openSession,
  sendMessage,
} from "../../adapters/store/commands"
import { inputId, replyId } from "../../model/message-turn"
import {
  emptyTranscript,
  type Transcript as TranscriptValue,
} from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { Transcript } from "./transcript"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

beforeAll(() => preloadReplyMarkdown())
beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const turns = (from: number, to: number, revision: number): TranscriptValue => ({
  ...emptyTranscript("b"),
  revision,
  history: { omitted: false, unconfirmed: false, earlier: from > 0 },
  ...(from > 0 ? { unread: { runs: [{ from: 0, to: from }], heads: [] } } : {}),
  messages: Array.from({ length: to - from }, (_, at) => from + at).flatMap((turn) => [
    {
      id: inputId(`t${turn}`),
      role: "user" as const,
      at: turn,
      turn,
      parts: [{ kind: "text" as const, text: `ask ${turn}` }],
    },
    {
      id: replyId(`t${turn}`),
      role: "agent" as const,
      at: turn,
      turn,
      parts: [{ kind: "text" as const, text: `answer ${turn}` }],
    },
  ]),
})

async function shown(transcript: TranscriptValue, source = fakeSource()) {
  source.transcripts.set("b", transcript)
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "b" }))
  store.dispatch(followWorkspace())
  await settle()
  await act(async () =>
    root.render(
      <StrictMode>
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <LimitsContext.Provider value={noLimits}>
              <Transcript
                sessionId="b"
                scrollRef={createRef()}
                onHeadingVisible={() => {}}
              />
            </LimitsContext.Provider>
          </ClockProvider>
        </Provider>
      </StrictMode>,
    ),
  )
  const go = (turnId: string, reply = false) =>
    act(async () => {
      store.dispatch(openSession({ sessionId: "b", turn: { turnId, reply } }))
      await settle()
    })
  return { store, source, go, asked: () => store.getState().workspace.turnAsked }
}

const linked = () =>
  [...host.querySelectorAll<HTMLElement>("[data-linked]")].map((row) => row.dataset.key)
const note = () =>
  host.querySelector<HTMLElement>("[data-linked-message]")?.dataset.linkedMessage
const drawn = () =>
  act(async () => {
    await new Promise((done) => setTimeout(done, 40))
  })

describe("[THREAD-018|test|goes-to-the-message] a link to one message", () => {
  it("marks the message it names, once, and again when pressed again", async () => {
    const { go, asked } = await shown(turns(0, 3, 1))
    await go("t1", true)
    expect(linked()).toEqual([replyId("t1")])
    expect(asked()).toBeNull()
    await go("t2")
    expect(linked()).toEqual([inputId("t2")])
    await go("t2")
    expect(linked()).toEqual([inputId("t2")])
    expect(note()).toBeUndefined()
  })

  it("reads earlier turns until the message is there", async () => {
    const source = fakeSource()
    const pages = [turns(4, 8, 2), turns(1, 8, 3)]
    source.loadEarlier = vi.fn(async () => {
      const page = pages.shift()
      if (!page) return false
      source.transcripts.set("b", page)
      source.emit({ kind: "transcript", transcript: page })
      return true
    })
    const { go } = await shown(turns(6, 8, 1), source)
    await go("t2", true)
    expect(note()).toBe("finding")
    for (let at = 0; at < 6 && linked().length === 0; at += 1) await drawn()
    expect(linked()).toEqual([replyId("t2")])
    expect(source.loadEarlier).toHaveBeenCalledTimes(2)
    expect(note()).toBeUndefined()
  })

  it("says so when the chat has no such message, and goes there if it arrives", async () => {
    const { go, source } = await shown(turns(0, 2, 1))
    const scroller = host.querySelector<HTMLElement>(
      ".workspace-transcript",
    ) as HTMLElement
    Object.defineProperty(scroller, "scrollHeight", { value: 1000 })
    Object.defineProperty(scroller, "clientHeight", { value: 100 })
    scroller.scrollTop = 0
    await go("t2")
    expect(note()).toBe("missing")
    await vi.waitFor(() => expect(scroller.scrollTop).toBe(900))
    expect(linked()).toEqual([])
    await act(async () => {
      source.emit({ kind: "transcript", transcript: turns(0, 3, 2) })
      await settle()
    })
    expect(linked()).toEqual([inputId("t2")])
    expect(note()).toBeUndefined()
  })

  it("asks once for a page that will not come, then says it was not found", async () => {
    const source = fakeSource()
    source.loadEarlier = vi.fn(async () => false)
    const { go } = await shown(turns(6, 8, 1), source)
    await go("t2")
    for (let at = 0; at < 6 && note() !== "missing"; at += 1) await drawn()
    expect(note()).toBe("missing")
    expect(source.loadEarlier).toHaveBeenCalledTimes(1)
  })

  it.each(["wheel", "pointerdown", "keydown"])(
    "lets go when the reader moves (%s)",
    async (sign) => {
      const { go, asked } = await shown(turns(0, 2, 1))
      await go("t9")
      await act(async () => {
        host.querySelector(".workspace-transcript")?.dispatchEvent(new Event(sign))
      })
      expect(asked()).toBeNull()
      expect(note()).toBeUndefined()
    },
  )

  it("is forgotten when the person sends a message", async () => {
    const { go, asked, store } = await shown(turns(0, 2, 1))
    await go("t9")
    await act(async () => {
      void store.dispatch(
        sendMessage({ sessionId: "b", text: "go on", initiator: "person" }),
      )
      await settle()
    })
    expect(asked()).toBeNull()
    expect(note()).toBeUndefined()
  })

  it("is forgotten when the chat is opened without a message", async () => {
    const { go, asked, store } = await shown(turns(0, 2, 1))
    await go("t9")
    await act(async () => void store.dispatch(openSession({ sessionId: "a" })))
    expect(asked()).toBeNull()
  })
})
