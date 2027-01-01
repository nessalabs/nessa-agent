// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import {
  followWorkspace,
  loadWorkspace,
  setComposerText,
} from "../../adapters/store/commands"
import { WorkspaceSourceError } from "../../application/ports"
import { selectComposerDraft } from "../../adapters/store/selectors"
import type { TranscriptQuestion } from "../../model/transcript"
import type { OwnerAsk, SessionSummary } from "../../model/workspace-index"
import { fakeSource, summary, testIndex, testStore, type FakeSource } from "../../testing"
import { ClockProvider } from "../../../../clock"
import { DecisionsProvider } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { Conversation } from "./conversation"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const SETTLE_MS = 500

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.animate ??= (() => ({ cancel() {} })) as never
  window.matchMedia ??= ((query: string) => ({
    matches: false,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  })) as unknown as typeof window.matchMedia
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

const wait = (ms = 0) => act(async () => vi.advanceTimersByTimeAsync(ms))

const ask: OwnerAsk = {
  askId: "fedcba9876543210fedcba9876543210",
  question: "Ship it?",
  choices: [
    { label: "Ship", consequence: "It goes out today." },
    { label: "Hold", consequence: "It waits." },
  ],
  recommended: 0,
  reason: "Tests pass.",
}

const question: TranscriptQuestion = {
  key: "k",
  executionId: "e1",
  questionId: "q1",
  message: "Two things",
  questions: ["One", "Two"].map((key) => ({
    key,
    prompt: `${key}?`,
    multiSelect: false,
    freeText: true,
    required: false,
    options: [
      { value: "x", label: `${key} ex` },
      { value: "y", label: `${key} why` },
    ],
  })),
}

async function shown(extra: Partial<SessionSummary>, source: FakeSource = fakeSource()) {
  const index = testIndex()
  source = Object.assign(
    source,
    fakeSource({
      ...index,
      sessions: index.sessions.map((session) =>
        session.id === "c" ? summary("c", "desktop", 100, "needs-you", extra) : session,
      ),
    }),
  )
  const store = testStore(source)
  await act(async () => {
    await store.dispatch(loadWorkspace())
    store.dispatch(followWorkspace())
  })
  const draw = (...keys: string[]) =>
    act(async () =>
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <DecisionsProvider source={undefined}>
              <DecisionAnswersProvider>
                {keys.map((key) => (
                  <Conversation key={key} sessionId="c" onHeadingVisible={() => {}} />
                ))}
              </DecisionAnswersProvider>
            </DecisionsProvider>
          </ClockProvider>
        </Provider>,
      ),
    )
  await draw("one")
  await wait()
  const type = (text: string) =>
    act(async () => void store.dispatch(setComposerText({ sessionId: "c", text })))
  const text = () => selectComposerDraft(store.getState(), "c")?.text ?? ""
  const sends = () => source.calls.filter((call) => call[0] === "send")
  const ends = async () => {
    const session = store.getState().workspace.sessions.c
    if (!session) throw new Error("no session")
    const { questions: _, ...rest } = session
    await act(async () =>
      source.emit({
        kind: "session",
        session: { ...rest, revision: session.revision + 1 },
      }),
    )
    await wait()
  }
  return { store, source, type, text, sends, draw, ends }
}

const card = () => host.querySelector<HTMLElement>("[data-chat-ask]")
const options = () => [
  ...host.querySelectorAll<HTMLButtonElement>("[data-chat-ask] .ask-card-option"),
]
const press = (button: HTMLButtonElement | undefined) => act(async () => button?.click())
const enter = () =>
  act(async () =>
    host
      .querySelector('textarea[aria-label="Message"]')
      ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })),
  )

it("[WINASK-001|test|on-the-message-box] asks on the message box and not in the chat", async () => {
  await shown({ ask })
  expect(card()?.closest(".desktop-composer")).not.toBeNull()
  expect(options().map((each) => each.querySelector("kbd")?.textContent)).toEqual([
    "A",
    "B",
  ])
  expect(host.querySelectorAll("[data-owner-ask]")).toHaveLength(1)
  expect(card()?.textContent).not.toContain("Skip")
})

it("[WINASK-002|test|one-press-answers] a press sends the option once, for that ask", async () => {
  const { sends } = await shown({ ask })
  await press(options()[1])
  expect(sends()).toHaveLength(0)
  await wait(SETTLE_MS)
  await press(options()[1])
  await press(options()[1])
  expect(sends()).toHaveLength(1)
  expect(sends()[0]?.[1]).toMatchObject({ text: "Hold", expectedAskId: ask.askId })
})

it("[WINASK-002|test|letter-and-enter] a letter marks its option and Enter sends it", async () => {
  const { sends, type, text } = await shown({ ask })
  await wait(SETTLE_MS)
  await type("b")
  expect(options().map((each) => each.hasAttribute("data-named"))).toEqual([false, true])
  await enter()
  expect(sends()[0]?.[1]).toMatchObject({ text: "Hold", expectedAskId: ask.askId })
  expect(text()).toBe("")
})

it("[WINASK-003|test|own-words] other words answer in the person's own words", async () => {
  const { sends, type } = await shown({ ask })
  await wait(SETTLE_MS)
  await type("Tomorrow, after lunch")
  await enter()
  expect(sends()[0]?.[1]).toMatchObject({
    text: "Tomorrow, after lunch",
    expectedAskId: ask.askId,
  })
})

it("[WINASK-003|test|too-soon-keeps-words] words sent too soon stay in the box", async () => {
  const { sends, type, text } = await shown({ ask })
  await type("b")
  await enter()
  expect(sends()).toHaveLength(0)
  expect(text()).toBe("b")
})

it("[WINASK-004|test|details-opens-decisions] Details opens that decision in the Decisions view", async () => {
  await shown({ ask })
  const opened: unknown[] = []
  const stop = desktopEventBus.on("open-decisions", (target) => opened.push(target))
  await press(
    host.querySelector<HTMLButtonElement>("[data-chat-ask-details]") ?? undefined,
  )
  stop()
  expect(opened).toEqual([{ sessionId: "c", askId: ask.askId, from: "chat" }])
})

it("[WINASK-002|test|answered-whole] several questions go out together, without a message", async () => {
  const { source, sends, type } = await shown({ questions: [question] })
  await wait(SETTLE_MS)
  await press(options()[1])
  await wait(SETTLE_MS)
  expect(card()?.textContent).toContain("2 of 2")
  await type("a")
  await enter()
  await enter()
  expect(source.calls.filter((call) => call[0] === "answerQuestion")).toEqual([
    [
      "answerQuestion",
      "c",
      "e1",
      "q1",
      [
        { key: "One", values: ["y"] },
        { key: "Two", values: ["x"] },
      ],
      "person",
    ],
  ])
  expect(sends()).toHaveLength(0)
})

it("[WINASK-003|test|words-come-back] words on a card come back when the question ends", async () => {
  const { type, text, ends } = await shown({ questions: [question] })
  await wait(SETTLE_MS)
  await type("my words")
  await enter()
  expect(text()).toBe("")
  await ends()
  expect(card()).toBeNull()
  expect(text()).toBe("my words")
})

it("[WINASK-003|test|words-come-back-once] words come back once, also when the chat is closed or shown twice", async () => {
  const { type, text, draw, ends } = await shown({ questions: [question] })
  await wait(SETTLE_MS)
  await type("my words")
  await enter()
  await draw("one", "two")
  await draw()
  await ends()
  await draw("one", "two")
  await wait()
  expect(text()).toBe("my words")
})

it("[WINASK-002|test|goes-on-after-a-break] a half-answered question still answers after leaving the chat", async () => {
  const { source, draw } = await shown({ questions: [question] })
  await wait(SETTLE_MS)
  await press(options()[1])
  await draw()
  await draw("again")
  await wait(SETTLE_MS)
  expect(card()?.textContent).toContain("2 of 2")
  await press(options()[0])
  await enter()
  expect(source.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(1)
})

it("[WINASK-003|test|one-answer-on-its-way] a letter typed while an answer is on its way stays in the box", async () => {
  const { source, sends, type, text } = await shown({ ask })
  source.hold("send")
  await wait(SETTLE_MS)
  await press(options()[1])
  await type("a")
  await enter()
  expect(sends()).toHaveLength(1)
  expect(text()).toBe("a")
  await act(async () => source.release("send"))
})

it("[WINASK-002|test|focus-goes-on] the message box has focus after an option was picked", async () => {
  await shown({ questions: [question] })
  await wait(SETTLE_MS)
  options()[0]?.focus()
  await press(options()[0])
  expect(document.activeElement?.getAttribute("aria-label")).toBe("Message")
})

const answerRow = () => host.querySelector<HTMLElement>("[data-answer]")

it("[WINASK-007|test|one-card-for-the-answer] the answer is one folded card in place of the message", async () => {
  await shown({ ask })
  await wait(SETTLE_MS)
  await press(options()[1])
  expect(answerRow()?.dataset.answer).toBe(ask.askId)
  expect(host.querySelector(".workspace-bubble")).toBeNull()
  const lines = () =>
    [...(answerRow()?.querySelectorAll("li") ?? [])].map((each) => each.textContent)
  expect(lines()).toEqual(["BHold, picked"])
  await press(answerRow()?.querySelector("button") ?? undefined)
  expect(lines()).toEqual(["AShip", "BHold, picked"])
})

it("[WINASK-007|test|unsent-answer-says-so] an answer that was not sent says so below its card", async () => {
  const { source } = await shown({ ask })
  source.send = async () => {
    throw new WorkspaceSourceError("unavailable")
  }
  await wait(SETTLE_MS)
  await press(options()[1])
  await wait()
  expect(answerRow()?.hasAttribute("data-unsent")).toBe(true)
  expect(answerRow()?.textContent).toContain("Hold")
  expect(answerRow()?.querySelector(".workspace-answer + *")?.textContent).toBeTruthy()
})
