// @vitest-environment jsdom
import { act, createRef } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it } from "vitest"
import { ClockProvider } from "../../../../clock"
import { ClipboardProvider } from "../../../../conversation"
import { loadWorkspace, openSession } from "../../adapters/store/commands"
import { workspaceActions } from "../../adapters/store/slice"
import { emptyTranscript, type Message as MessageValue } from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { DecisionsProvider } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { Transcript } from "./transcript"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

let root: Root
let host: HTMLDivElement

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

function userMessage(id: string, text: string, turn: number): MessageValue {
  return {
    id,
    role: "user",
    at: 1_700_000_000_000 + turn * 1000,
    turn,
    parts: [{ kind: "text", text }],
  }
}

it("[UIPERF-001|unit|session-switch-resets-entrance-tracking] resets stayPut, shownBefore, and arrived when switching sessionId on the same Transcript instance", async () => {
  const source = fakeSource()
  source.transcripts.set("a", {
    ...emptyTranscript("a"),
    revision: 1,
    messages: [userMessage("a-1", "First chat message", 0)],
  })
  source.transcripts.set("b", {
    ...emptyTranscript("b"),
    revision: 1,
    messages: [userMessage("b-1", "Second chat message", 0)],
  })
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  store.dispatch(openSession({ sessionId: "b" }))
  await settle()

  const scrollRef = createRef<HTMLDivElement>()
  const renderTranscript = (sessionId: string) => (
    <Provider store={store}>
      <ClockProvider now={() => 1_700_000_000_000} elapsed={() => 0}>
        <ClipboardProvider write={async () => {}}>
          <DecisionsProvider source={undefined}>
            <DecisionAnswersProvider>
              <Transcript
                sessionId={sessionId}
                scrollRef={scrollRef}
                onHeadingVisible={() => {}}
                jumpSlot={null}
                own
              />
            </DecisionAnswersProvider>
          </DecisionsProvider>
        </ClipboardProvider>
      </ClockProvider>
    </Provider>
  )

  await act(async () => root.render(renderTranscript("a")))
  expect(host.textContent).toContain("First chat message")
  expect(host.querySelectorAll("[data-new]")).toHaveLength(0)

  await act(async () => root.render(renderTranscript("b")))
  expect(host.textContent).toContain("Second chat message")
  expect(host.querySelectorAll("[data-new]")).toHaveLength(0)

  await act(async () => root.render(renderTranscript("c")))
  await act(async () => {
    store.dispatch(
      workspaceActions.transcriptLoaded({
        transcript: {
          ...emptyTranscript("c"),
          revision: 1,
          messages: [userMessage("c-1", "Third chat initial", 0)],
        },
      }),
    )
  })
  expect(host.textContent).toContain("Third chat initial")
  expect(host.querySelectorAll("[data-new]")).toHaveLength(0)

  await act(async () => {
    store.dispatch(
      workspaceActions.transcriptLoaded({
        transcript: {
          ...emptyTranscript("c"),
          revision: 2,
          messages: [
            userMessage("c-1", "Third chat initial", 0),
            userMessage("c-2", "Brand new arrival", 1),
          ],
        },
      }),
    )
  })
  expect(host.textContent).toContain("Brand new arrival")
  expect(host.querySelectorAll("[data-new]")).toHaveLength(1)
})
