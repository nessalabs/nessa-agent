// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { desktopEventBus } from "../../../adapters/desktop-event-bus"
import {
  addComposerQuote,
  followWorkspace,
  loadWorkspace,
  sendMessage,
  setComposerText,
} from "../../adapters/store/commands"
import { WorkspaceSourceError } from "../../application/ports"
import { selectComposerDraft } from "../../adapters/store/selectors"
import type { TranscriptQuestion } from "../../model/transcript"
import type { OwnerAsk, SessionSummary } from "../../model/workspace-index"
import { fakeSource, summary, testIndex, testStore, type FakeSource } from "../../testing"
import { ClockProvider } from "../../../../clock"
import { withKeysNamed } from "../../../secrets/model/named-text"
import { sampleMachineFolders } from "../../../folder-picker/testing"
import { MachineFoldersContext } from "../../../folder-picker/ui/machine-folders-context"
import { DecisionsProvider } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { useChatAsk, type ChatAskBox } from "./use-chat-ask"
import { Conversation } from "./conversation"

class Observer {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const SETTLE_MS = 500
const folders = sampleMachineFolders()

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  Object.assign(globalThis, { ResizeObserver: Observer, IntersectionObserver: Observer })
  Element.prototype.scrollTo ??= () => {}
  Element.prototype.scrollIntoView ??= () => {}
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
            <MachineFoldersContext.Provider value={folders}>
              <DecisionsProvider source={undefined}>
                <DecisionAnswersProvider>
                  {keys.map((key) => (
                    <Conversation key={key} sessionId="c" onHeadingVisible={() => {}} />
                  ))}
                </DecisionAnswersProvider>
              </DecisionsProvider>
            </MachineFoldersContext.Provider>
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

it.each(["not-ready", "unavailable"] as const)(
  "[WINASK-007|test|unsent-answer-says-so] an answer that was %s says so below its card, and after Dismiss only where it still blocks",
  async (reason) => {
    const { source, draw } = await shown({ ask })
    source.send = async () => {
      throw new WorkspaceSourceError(reason)
    }
    await wait(SETTLE_MS)
    await press(options()[1])
    await wait()
    const failure = () => card()?.querySelector("[data-decisions-failure]")
    expect(answerRow()?.hasAttribute("data-unsent")).toBe(true)
    expect(answerRow()?.textContent).toContain("Hold")
    expect(answerRow()?.querySelector(".workspace-answer + *")?.textContent).toBeTruthy()
    expect(failure()).toBeNull()
    await press(
      host.querySelector<HTMLButtonElement>("[data-unsent-dismiss]") ?? undefined,
    )
    await wait()
    await draw()
    await draw("again")
    await wait(SETTLE_MS)
    expect(answerRow()).toBeNull()
    const isBlocked = reason === "unavailable"
    expect(card()?.hasAttribute("data-blocked")).toBe(isBlocked)
    expect(failure() !== null).toBe(isBlocked)
  },
)

it("[WINASK-003|test|ordinary-message] words with a quote, or for a question that takes none, are a message", async () => {
  const quoted = await shown({ ask })
  await wait(SETTLE_MS)
  await act(async () =>
    quoted.store.dispatch(
      addComposerQuote({ sessionId: "c", quote: "A line", comment: "" }),
    ),
  )
  await quoted.type("b")
  await enter()
  expect(quoted.sends()).toHaveLength(1)
  expect(quoted.sends()[0]?.[1]).not.toHaveProperty("expectedAskId")
  expect(answerRow()).toBeNull()

  await act(async () => root.render(null))
  const closed = {
    ...question,
    questions: question.questions.map((each) => ({ ...each, freeText: false })),
  }
  const closedCard = await shown({ questions: [closed] })
  await wait(SETTLE_MS)
  await closedCard.type("Something else")
  await enter()
  expect(closedCard.sends()[0]?.[1]).toMatchObject({ text: "Something else" })
})

it("[WINASK-003|test|sent-before-it-was-asked] a message sent before the question came does not answer it", async () => {
  let asking: ChatAskBox | undefined
  const Probe = () => {
    asking = useChatAsk("c", "", () => {})
    return asking.ask?.card
  }
  const { store, source } = await shown({})
  await act(async () =>
    root.render(
      <Provider store={store}>
        <DecisionsProvider source={undefined}>
          <DecisionAnswersProvider>
            <Probe />
          </DecisionAnswersProvider>
        </DecisionsProvider>
      </Provider>,
    ),
  )
  asking?.onPress()
  expect(asking?.say("b", true)).toBe("message")
  const session = store.getState().workspace.sessions.c
  if (!session) throw new Error("no session")
  await act(async () =>
    source.emit({
      kind: "session",
      session: { ...session, ask, revision: session.revision + 1 },
    }),
  )
  await wait(SETTLE_MS)
  expect(asking?.ask?.onEnter).toBeDefined()
  expect(asking?.say("b", true)).toBe("held")
  asking?.onPress()
  let said: string | undefined
  await act(async () => void (said = asking?.say("b", true)))
  expect(said).toBe("taken")
})

it("[WINASK-003|test|words-survive-a-skip] words come back when the question was skipped, known or not", async () => {
  const required = {
    ...question,
    questions: question.questions.map((each) => ({ ...each, required: true })),
  }
  const { source, type, text, ends } = await shown({ questions: [required] })
  source.answerQuestion = async () => {
    throw new WorkspaceSourceError("unavailable")
  }
  await wait(SETTLE_MS)
  await type("my long words")
  await enter()
  await wait(SETTLE_MS)
  await press(
    host.querySelector<HTMLButtonElement>(
      ".ask-card-skip:not([data-chat-ask-details])",
    ) ?? undefined,
  )
  await wait()
  await ends()
  expect(text()).toBe("my long words")
})

const folderAsk: OwnerAsk = {
  ...ask,
  choices: [
    { label: "Choose a folder", consequence: "I start there.", picks: "folder" },
    { label: "Hold", consequence: "It waits." },
  ],
}

it.each(["Choose", "Cancel"])(
  "[WINASK-006|test|folder-first] sends nothing before the folder window says %s",
  async (ending) => {
    const { sends } = await shown({ ask: folderAsk })
    await wait(SETTLE_MS)
    await press(options()[0])
    await wait(50)
    const folder = () => document.querySelector<HTMLElement>("[data-folder-window]")
    expect(folder()).not.toBeNull()
    expect(sends()).toHaveLength(0)
    const inWindow = async (selector: string, text: string) => {
      const found = [...(folder()?.querySelectorAll<HTMLElement>(selector) ?? [])].find(
        (each) => each.textContent === text,
      )
      await act(async () => {
        found?.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true, button: 0 }))
        found?.click()
      })
      await wait(50)
    }
    if (ending === "Choose") await inWindow('[role="option"]', "code")
    await inWindow("button", ending)
    expect(folder()).toBeNull()
    expect(sends().map((call) => (call[1] as { text: string }).text)).toEqual(
      ending === "Choose" ? ["Choose a folder. /Users/saurav/code on my computer"] : [],
    )
  },
)

it("[WINASK-007|test|one-card-for-the-answer] any message that answers is the card, and a second one is none", async () => {
  const { store } = await shown({ ask })
  for (const text of ["Hold", "And tell me when"])
    await act(async () => {
      await store.dispatch(sendMessage({ sessionId: "c", text, initiator: "person" }))
    })
  await wait()
  expect(host.querySelectorAll("[data-answer]")).toHaveLength(1)
  expect(answerRow()?.textContent).toContain("Hold")
  expect(host.querySelector(".workspace-bubble")?.textContent).toContain(
    "And tell me when",
  )
})

it("[WINASK-007|test|one-answer-for-a-decision] a message after words that may be the answer is not the card", async () => {
  const { store } = await shown({ ask })
  for (const text of ["hold", "After lunch"])
    await act(async () => {
      await store.dispatch(sendMessage({ sessionId: "c", text, initiator: "person" }))
    })
  await wait()
  expect(answerRow()).toBeNull()
  expect(host.textContent).toContain("After lunch")
})

it("[WINASK-007|test|stays-a-message] a button pressed in an agent's view is no answer", async () => {
  const { store } = await shown({ ask })
  await act(async () => {
    await store.dispatch(
      sendMessage({
        sessionId: "c",
        text: "Hold",
        initiator: "person",
        press: { view: "v", version: 1, action: "a" } as never,
      }),
    )
  })
  expect(answerRow()).toBeNull()
})

it("[WINASK-003|test|words-survive-a-skip] a refused skip leaves the words in one place", async () => {
  const optional = { ...question, questions: question.questions.slice(0, 1) }
  const { source, type, text, ends } = await shown({ questions: [optional] })
  source.answerQuestion = async () => {
    throw new WorkspaceSourceError("not-ready")
  }
  await wait(SETTLE_MS)
  await type("my words")
  await enter()
  await wait(SETTLE_MS)
  const back = text()
  await press(
    host.querySelector<HTMLButtonElement>(
      ".ask-card-skip:not([data-chat-ask-details])",
    ) ?? undefined,
  )
  await wait()
  await ends()
  expect(back + text()).toBe("my words")
})

it("[WINASK-007|test|unsent-answer-says-so] an answer nobody confirmed says so on the card", async () => {
  await shown({ ask })
  await wait(SETTLE_MS)
  await press(options()[1])
  await wait()
  expect(card()?.querySelector("[data-decisions-failure]")?.textContent).toContain(
    "Message sent",
  )
})

it("[WINASK-003|test|own-words] the card shows own words without what an agent is told about a key", async () => {
  const { type } = await shown({ questions: [question] })
  await wait(SETTLE_MS)
  await type(withKeysNamed("use $ONE", [], ["ONE"]))
  await enter()
  await press(
    host.querySelector<HTMLButtonElement>('[aria-label="Previous question"]') ??
      undefined,
  )
  expect(card()?.textContent).toContain("You wrote: use $ONE")
  expect(card()?.textContent).not.toContain("kept by Nessa")
})
