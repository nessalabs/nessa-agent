import { WorkspaceSendFailure } from "../send-failure"
// @vitest-environment jsdom
/**
 * A conversation as drawn: each kind of part, a message the source refused,
 * and an approval that asks once and says why an answer did not arrive.
 */
import { act, StrictMode, createRef } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest"
import { preloadReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import {
  answerQuestion,
  loadWorkspace,
  followWorkspace,
  openSession,
  sendMessage,
  resendMessage,
} from "../../adapters/store/commands"
import { transcriptFrom } from "../../adapters/gateway/gateway-views"
import { GATEWAY_NOW_MS, view } from "../../adapters/gateway/fake-gateway"
import { workspaceActions } from "../../adapters/store/slice"
import { ClockProvider } from "../../../../clock"
import { ClipboardProvider } from "../../../../conversation"
import {
  emptyTranscript,
  type Transcript as TranscriptValue,
} from "../../model/transcript"
import { fakeSource, settle, testStore } from "../../testing"
import { DecisionsProvider } from "../chrome/decisions-source"
import { DecisionAnswersProvider } from "../decisions/decision-answers"
import { failureCopy, readFailureCopy } from "../failure-copy"
import { approvalHead, approvalReason } from "./approval-request"
import { spoken } from "./said"
import { QuestionCard } from "./question-card"
import { Transcript } from "./transcript"
import { LimitsContext } from "../../../settings/ui/teams-context"
import { qualifyEntityId } from "../../model/gateway-id"
import { Message } from "./message"
import { noLimits, type LimitsRead } from "../../../settings/ui/use-limits"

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

function rowsScrollWithTheScroller() {
  return vi
    .spyOn(HTMLElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLElement) {
      const scroller = this.parentElement?.closest(".workspace-transcript")
      const top = scroller instanceof HTMLElement ? -scroller.scrollTop : 0
      return new DOMRect(0, top, 0, 0)
    })
}

const placeQuestion = {
  key: "k-place",
  executionId: "e1",
  questionId: "place",
  message: "Two things before I publish",
  questions: ["where", "when"].map((key) => ({
    key,
    prompt: `Pick ${key}`,
    multiSelect: false,
    freeText: false,
    required: false,
    options: [{ value: "here", label: "Here" }],
  })),
}

const conversation: TranscriptValue = {
  ...emptyTranscript("b"),
  revision: 1,
  messages: [
    {
      id: "m1",
      role: "user",
      at: 1,
      parts: [{ kind: "text", text: "Why `cargo` fails?" }],
    },
    {
      id: "m2",
      role: "agent",
      at: 2,
      parts: [
        { kind: "step", step: "read", label: "Read", detail: "Cargo.toml" },
        {
          kind: "step",
          step: "edit",
          label: "Edited",
          detail: "lib.rs",
          added: 3,
          removed: 1,
        },
        { kind: "text", text: "It is **the lockfile**." },
        { kind: "code", code: "cargo update" },
        { kind: "list", items: ["one", "two"] },
      ],
    },
  ],
  approvals: [
    {
      id: "ap",
      command: "cargo test",
      reason: "Runs the tests.",
      origin: { kind: "agent" },
      options: [
        { id: "deny", label: "Deny", choice: "deny" },
        { id: "always", label: "Always Allow", choice: "always" },
        { id: "once", label: "Allow Once", choice: "once" },
      ],
      ask: "tool",
    },
  ],
}

/** The host's clipboard, as every test's window supplies it. */
const clipboardWrite = vi.fn((_text: string) => Promise.resolve())

// Replies parse with a module loaded on first draw; on a loaded machine the
// first test's assertions can run before it lands, so it loads up front.
beforeAll(() => preloadReplyMarkdown())

async function shown(
  source = fakeSource(),
  shownConversation = conversation,
  onHeadingVisible: (visible: boolean) => void = () => {},
  limits: LimitsRead = noLimits,
) {
  source.transcripts.set("b", shownConversation)
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "b" }))
  await settle()
  await act(async () => {
    root.render(
      <StrictMode>
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <ClipboardProvider write={clipboardWrite}>
              <LimitsContext.Provider value={limits}>
                <Transcript
                  sessionId="b"
                  scrollRef={createRef()}
                  onHeadingVisible={onHeadingVisible}
                />
              </LimitsContext.Provider>
              <WorkspaceSendFailure sessionId="b" />
            </ClipboardProvider>
          </ClockProvider>
        </Provider>
      </StrictMode>,
    )
  })
  return { store, source }
}

const buttons = () =>
  [...host.querySelectorAll<HTMLButtonElement>(".workspace-approval-actions button")].map(
    (button) => [
      button.getAttribute("aria-label") ?? button.textContent,
      button.disabled,
    ],
  )

const unreadConversation = "Nessa couldn’t read this chat just now."

async function failedRead(reason: "unavailable" | "signed-out") {
  const source = fakeSource()
  source.refuse("transcript", reason)
  const store = testStore(source)
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "b" }))
  await settle()
  await act(async () => {
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1000} elapsed={() => 1000}>
          <Transcript sessionId="b" scrollRef={createRef()} onHeadingVisible={() => {}} />
        </ClockProvider>
      </Provider>,
    )
  })
  return source
}

describe("a conversation that cannot be read", () => {
  it("[CHATMOVE-009] says so under the older words of a chat that moved", async () => {
    const here = { ...conversation, gatewayId: "local" }
    const { store, source } = await shown(fakeSource(), here)
    source.refuse("transcript", "unavailable")
    const held = store.getState().workspace.sessions["b"]
    if (!held) throw new Error("The chat is not listed")
    const session = { ...held, gatewayId: "gw-box", revision: held.revision + 1 }
    await act(async () => {
      store.dispatch(
        workspaceActions.updateReceived({ update: { kind: "session", session } }),
      )
      await settle()
    })
    const note = host.querySelector(".workspace-transcript-note[role=status]")
    expect(note?.querySelector("p")?.textContent).toBe(unreadConversation)
    expect(host.querySelector("[data-message-id], [data-role]")).not.toBeNull()
    const reads = () => source.calls.filter(([call]) => call === "transcript").length
    const before = reads()
    source.transcripts.set("b", { ...conversation, gatewayId: "gw-box", revision: 90 })
    await act(async () => {
      note?.querySelector("button")?.click()
      await settle()
    })
    expect(reads()).toBe(before + 1)
  })

  it("says what it could not read, not that a call is unconfirmed, and reads it again", async () => {
    const source = await failedRead("unavailable")
    const note = host.querySelector(".workspace-transcript-note")
    expect(note?.querySelector("p")?.textContent).toBe(unreadConversation)
    expect(note?.querySelector("p")?.textContent).toBe(
      readFailureCopy("unavailable", "conversation"),
    )
    expect(note?.querySelector("p")?.textContent).not.toBe(failureCopy("unavailable"))
    expect(note?.querySelector("button")?.textContent).toBe("Try Again")
    source.refuse("transcript", undefined)
    const asked = source.calls.filter(
      (call) => call[0] === "transcript" && call[1] === "b",
    ).length
    await act(async () => {
      note?.querySelector("button")?.click()
      await settle()
    })
    expect(
      source.calls.filter((call) => call[0] === "transcript" && call[1] === "b"),
    ).toHaveLength(asked + 1)
    expect(host.querySelector(".workspace-transcript-note")).toBeNull()
  })

  it("says the window is signed out in the same words as any call", async () => {
    await failedRead("signed-out")
    const said = host.querySelector(".workspace-transcript-note p")?.textContent
    expect(said).toBe("This window isn’t signed in to the local server.")
    expect(said).toBe(readFailureCopy("signed-out", "conversation"))
  })
})

describe("a bounded conversation", () => {
  const notices = () =>
    [...host.querySelectorAll("[data-history-extent]")].map(
      (notice) => notice.textContent,
    )

  it("says at once when the view left history out, and when that history is not confirmed", async () => {
    await shown(fakeSource(), {
      ...conversation,
      history: { omitted: true, unconfirmed: true },
    })
    expect(notices()).toEqual([
      "Some conversation content is not shown.",
      "Conversation history is not confirmed. Recent activity may be missing.",
    ])
    expect(host.querySelector(".workspace-bubble")?.textContent).toContain("cargo")
  })

  it("says nothing of history the view says is whole", async () => {
    await shown()
    expect(notices()).toEqual([])
  })

  it("replaces the notice and the messages when a later view is the whole conversation", async () => {
    const source = fakeSource()
    const { store } = await shown(source, {
      ...conversation,
      revision: 4,
      history: { omitted: true, unconfirmed: false },
    })
    expect(notices()).toEqual(["Some conversation content is not shown."])
    store.dispatch(followWorkspace())
    const next: TranscriptValue = {
      ...conversation,
      revision: 5,
      messages: [
        ...conversation.messages,
        {
          id: "m3",
          role: "agent",
          at: 3,
          parts: [{ kind: "text", text: "The rest of it." }],
        },
      ],
    }
    await act(async () => {
      source.emit({ kind: "transcript", transcript: next })
      await settle()
    })
    expect(notices()).toEqual([])
    const texts = [...host.querySelectorAll(".workspace-message")].map(
      (message) => message.textContent,
    )
    expect(texts).toHaveLength(3)
    expect(texts.filter((text) => text?.includes("Why cargo fails?"))).toHaveLength(1)
    expect(texts.filter((text) => text?.includes("The rest of it."))).toHaveLength(1)
  })
})

describe("a transcript", () => {
  it("draws prose, steps, code and lists, and says when a message was not sent", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await shown(source)
    await act(async () => {
      await store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "Try again" }),
      )
    })
    expect(host.querySelector(".workspace-heading h2")?.textContent).toBe("Session b")
    expect(host.querySelector(".workspace-bubble code")?.textContent).toBe("cargo")
    // The turn has ended, so its steps are one line until opened.
    const work = host.querySelector<HTMLButtonElement>(
      ".workspace-work [data-slot=tool-trace-line]",
    )
    expect(work?.textContent).toContain("Ran 2 tools")
    expect(work?.getAttribute("aria-expanded")).toBe("false")
    await act(async () => work?.click())
    expect(work?.getAttribute("aria-expanded")).toBe("true")
    expect(
      [...host.querySelectorAll("[data-slot=tool-trace-step]")].map(
        (step) => step.textContent,
      ),
    ).toEqual(["ReadCargo.toml", "Editedlib.rs3 additions, 1 deletion+3-1"])
    expect(host.querySelector(".workspace-message-body strong")?.textContent).toBe(
      "the lockfile",
    )
    expect(host.querySelector(".workspace-code")?.textContent).toBe("cargo update")
    expect(host.querySelectorAll(".workspace-list-items li")).toHaveLength(2)
    const failed = host.querySelector("[data-send-failure]")
    expect(failed?.querySelector("span > span")?.textContent).toBe("Error sending")
    expect(
      [...(failed?.querySelectorAll("button") ?? [])].map(
        (b) => b.textContent || b.getAttribute("aria-label"),
      ),
    ).toEqual(["Copy error details", "Send again", "Discard"])
  })

  it("[ARTIFACT-019] keeps the unsent row on a folded thread ask", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await shown(source)
    await act(async () => {
      await store.dispatch(
        sendMessage({
          initiator: "person",
          sessionId: "b",
          text: "Shorten this",
          artifact: {
            artifactId: "a".repeat(32),
            version: 1,
            commentId: "c".repeat(32),
          },
        }),
      )
    })
    const ask = host.querySelector(`[data-thread-ask="${"c".repeat(32)}"]`)
    expect(ask?.querySelector(".workspace-thread-ask")).not.toBeNull()
    expect(ask?.getAttribute("data-unsent")).toBe("true")
    expect(
      [...(ask?.querySelectorAll(".workspace-unsent button") ?? [])]
        .filter((b) => b.textContent)
        .map((b) => b.textContent),
    ).toEqual(["Send again", "Dismiss"])
  })

  it("shows a failed turn's status and diagnostic apart from a message that was not sent", async () => {
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        {
          id: "m1",
          role: "user",
          at: 1,
          parts: [{ kind: "text", text: "Check the deploy." }],
          terminal: { status: "failed", error: "Provider connection lost" },
        },
        {
          id: "m2",
          role: "agent",
          at: 2,
          parts: [{ kind: "text", text: "Halfway" }],
          terminal: { status: "cancelled", error: "Stopped" },
        },
        {
          id: "m3",
          role: "user",
          at: 3,
          parts: [{ kind: "text", text: "Wait." }],
          terminal: { status: "unresolved" },
        },
      ],
      approvals: [],
    })
    const marks = [...host.querySelectorAll<HTMLElement>("[data-turn-terminal]")]
    expect(marks.map((mark) => mark.dataset.turnTerminal)).toEqual([
      "failed",
      "cancelled",
      "unresolved",
    ])
    expect(marks.map((mark) => mark.dataset.turnError ?? null)).toEqual([
      "Provider connection lost",
      "Stopped",
      null,
    ])
    expect(marks.map((mark) => mark.querySelector("span")?.textContent)).toEqual([
      "Failed",
      "Cancelled",
      "Unresolved",
    ])
    expect(host.textContent).toContain("Check the deploy.")
    expect(host.textContent).toContain("Halfway")
    expect(host.querySelector("[data-send-failure]")).toBeNull()
  })

  it("[USAGE-007|test|chat-line-in-transcript] a turn stopped at a cost limit shows one line, with Change limit only for an admin", async () => {
    const stopped = {
      ...conversation,
      messages: [
        {
          id: "m1",
          role: "user" as const,
          at: 1,
          parts: [{ kind: "text" as const, text: "Ship it." }],
        },
        {
          id: "m2",
          role: "agent" as const,
          at: 2,
          parts: [],
          terminal: {
            status: "failed" as const,
            costLimit: { scope: "team" as const, period: "month" as const },
          },
        },
      ],
      approvals: [],
    }
    const opened: unknown[] = []
    const onOpen = (event: Event) =>
      opened.push((event as CustomEvent<{ tab?: string }>).detail.tab)
    window.addEventListener("nessa:open-settings", onOpen)
    await shown(fakeSource(), stopped)
    const line = host.querySelector<HTMLElement>("[data-usage-stop]")
    expect(line?.dataset.usageStop).toBe("team")
    expect(line?.querySelector("span")?.textContent).toBe(
      "This team reached its cost limit.",
    )
    expect(host.querySelector("[data-turn-terminal]")).toBeNull()
    await act(async () => line?.querySelector("button")?.click())
    window.removeEventListener("nessa:open-settings", onOpen)
    expect(opened).toEqual(["usage"])

    act(() => root.unmount())
    root = createRoot(host)
    await shown(fakeSource(), stopped, () => {}, { ...noLimits, access: "closed" })
    expect(host.querySelector("[data-usage-stop]")?.textContent).toBe(
      "This team reached its cost limit.",
    )
    expect(host.querySelector("[data-usage-stop] button")).toBeNull()
  })

  it("[WORDS-004|test|quotes-above-the-message] shows the person's words an agent passed on as quotes", async () => {
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        {
          id: "m1",
          role: "user",
          at: 1,
          parts: [{ kind: "text", text: "Rename the pay button." }],
          agent: { sessionId: "lead", turnId: "x1" },
          personWords: [
            { turnId: "x1", text: "Keep the old id" },
            { turnId: "x0", text: "Pay now, please" },
          ],
        },
      ],
      approvals: [],
    })
    const quotes = [...host.querySelectorAll('[aria-label="Quoted in this message"] li')]
    expect(quotes.map((quote) => quote.textContent)).toEqual([
      expect.stringContaining("Keep the old id"),
      expect.stringContaining("Pay now, please"),
    ])
    expect(host.querySelector(".workspace-bubble")?.textContent).toBe(
      "Rename the pay button.",
    )
  })

  it("[USAGE-007|test|chat-line-in-transcript] a thread report whose turn stopped at a cost limit shows the line", async () => {
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        {
          id: "m1",
          role: "user",
          at: 1,
          parts: [
            {
              kind: "text",
              text: "[Thread report] Thread t1 finished the turn you sent it (execution x1): completed.\n\nIts reply:\nDone.",
            },
          ],
          agent: { sessionId: "t1", turnId: "x1" },
          terminal: {
            status: "failed",
            costLimit: { scope: "organization", period: "day" },
          },
        },
      ],
      approvals: [],
    })
    expect(host.querySelector('[data-role="thread-report"]')).not.toBeNull()
    expect(
      host.querySelector(
        '[data-role="thread-report"] [data-usage-stop="organization"] span',
      )?.textContent,
    ).toBe("This organization reached its cost limit.")
  })

  it("[USAGE-007|test|chat-line-in-transcript] a chat on another gateway shows the line without Change limit", async () => {
    await act(async () =>
      root.render(
        <Provider store={testStore()}>
          {" "}
          <LimitsContext.Provider value={noLimits}>
            <Message
              sessionId={qualifyEntityId("box-1", "b")}
              isNew={false}
              message={{
                id: "m2",
                role: "agent",
                at: 2,
                parts: [],
                terminal: {
                  status: "failed",
                  costLimit: { scope: "team", period: "month" },
                },
              }}
            />
          </LimitsContext.Provider>
        </Provider>,
      ),
    )
    expect(host.querySelector("[data-usage-stop] span")?.textContent).toBe(
      "This team reached its cost limit.",
    )
    expect(host.querySelector("[data-usage-stop] button")).toBeNull()
  })

  it("shows the gateway's interaction notice in its own words", async () => {
    await shown(fakeSource(), {
      ...conversation,
      approvals: [],
      interactionNotice: "A review was left out of this view.",
    })
    expect(host.querySelector("[data-interaction-notice]")?.textContent).toBe(
      "A review was left out of this view.",
    )
  })

  it("points to Needs you for a question, and Answer opens it there on that question", async () => {
    const source = fakeSource()
    const { store } = await shown(source, {
      ...conversation,
      approvals: [],
      questions: [placeQuestion],
    })
    store.dispatch(followWorkspace())
    const card = () => host.querySelector<HTMLElement>('[data-question="place"]')
    expect(card()?.textContent).toContain("is asking you 2 questions")
    expect(card()?.querySelectorAll("[data-question-list] li")).toHaveLength(2)
    expect(card()?.querySelector('input[type="radio"]')).toBeNull()
    const opened: unknown[] = []
    const listen = (event: Event) => opened.push((event as CustomEvent).detail)
    window.addEventListener("nessa:open-decisions", listen)
    await act(async () =>
      card()?.querySelector<HTMLButtonElement>("[data-question-answer]")?.click(),
    )
    window.removeEventListener("nessa:open-decisions", listen)
    expect(opened).toEqual([{ sessionId: "b", askId: "k-place" }])
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(0)
  })

  it("skips a question once from its card, through the window's answers", async () => {
    const source = fakeSource()
    source.hold("answerQuestion")
    const { store } = await shown(source, {
      ...conversation,
      approvals: [],
      questions: [placeQuestion],
    })
    store.dispatch(followWorkspace())
    await settle()
    const session = store.getState().workspace.sessions.b
    if (!session) throw new Error("no session b")
    source.emit({
      kind: "session",
      session: { ...session, questions: [placeQuestion], revision: session.revision + 1 },
    })
    await settle()
    await act(async () => {
      root.render(
        <StrictMode>
          <Provider store={store}>
            <DecisionsProvider source={undefined}>
              <DecisionAnswersProvider>
                <QuestionCard sessionId="b" question={placeQuestion} />
                <QuestionCard sessionId="b" question={placeQuestion} />
              </DecisionAnswersProvider>
            </DecisionsProvider>
          </Provider>
        </StrictMode>,
      )
    })
    const skips = () => [
      ...host.querySelectorAll<HTMLButtonElement>("[data-question-skip]"),
    ]
    expect(skips().map((skip) => skip.disabled)).toEqual([false, false])
    await act(async () => {
      skips()[0]?.click()
      skips()[1]?.click()
      await settle()
    })
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toEqual([
      ["answerQuestion", "b", "e1", "place", null, "person"],
    ])
    expect(skips().every((skip) => skip.disabled)).toBe(true)
    await act(async () => {
      await source.release("answerQuestion")
      await settle()
    })
  })

  it("leaves a question this window is not showing unanswered", async () => {
    const source = fakeSource()
    const { store } = await shown(source, { ...conversation, approvals: [] })
    const missed = await store.dispatch(
      answerQuestion({
        sessionId: "b",
        executionId: "e1",
        questionId: "place",
        choices: null,
        initiator: "person",
      }),
    )
    expect(missed).toEqual({ status: "not-asked" })
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(0)
  })

  it("does not send a question again while the first answer is on its way", async () => {
    const source = fakeSource()
    source.hold("answerQuestion")
    const { store } = await shown(source, {
      ...conversation,
      approvals: [],
      questions: [
        {
          executionId: "e1",
          questionId: "place",
          message: "Where should this land?",
          questions: [
            {
              key: "where",
              prompt: "Pick a place",
              multiSelect: false,
              freeText: false,
              required: false,
              options: [{ value: "here", label: "Here" }],
            },
          ],
        },
      ],
    })
    const ask = {
      sessionId: "b",
      executionId: "e1",
      questionId: "place",
      choices: null,
      initiator: "person" as const,
    }
    const first = store.dispatch(answerQuestion(ask))
    const second = store.dispatch(answerQuestion(ask))
    await settle()
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(1)
    await source.release("answerQuestion")
    expect(await first).toEqual({ status: "sent" })
    expect(await second).toEqual({ status: "sent" })
  })

  it("does not report a different answer as sent while one is already on its way", async () => {
    const source = fakeSource()
    source.hold("answerQuestion")
    const { store } = await shown(source, {
      ...conversation,
      approvals: [],
      questions: [
        {
          executionId: "e1",
          questionId: "place",
          message: "Where should this land?",
          questions: [
            {
              key: "where",
              prompt: "Pick a place",
              multiSelect: false,
              freeText: false,
              required: false,
              options: [{ value: "here", label: "Here" }],
            },
          ],
        },
      ],
    })
    const skip = {
      sessionId: "b",
      executionId: "e1",
      questionId: "place",
      choices: null,
      initiator: "person" as const,
    }
    const answer = {
      ...skip,
      choices: [{ key: "where", values: ["here"] }],
    }
    const first = store.dispatch(answerQuestion(skip))
    const otherInitiator = store.dispatch(answerQuestion({ ...skip, initiator: "agent" }))
    const otherChoice = store.dispatch(answerQuestion(answer))
    const same = store.dispatch(answerQuestion(skip))
    const settled = { otherInitiator: false, otherChoice: false }
    void otherInitiator.then(() => {
      settled.otherInitiator = true
    })
    void otherChoice.then(() => {
      settled.otherChoice = true
    })
    await settle()
    expect(settled).toEqual({ otherInitiator: true, otherChoice: true })
    expect(await otherInitiator).toEqual({ status: "different" })
    expect(await otherChoice).toEqual({ status: "different" })
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toEqual([
      ["answerQuestion", "b", "e1", "place", null, "person"],
    ])
    source.refuse("answerQuestion", "unavailable")
    await source.release("answerQuestion")
    expect(await first).toEqual({ status: "unknown", reason: "unavailable" })
    expect(await same).toEqual({ status: "unknown", reason: "unavailable" })
    source.refuse("answerQuestion", undefined)
    expect(await store.dispatch(answerQuestion(answer))).toEqual({ status: "sent" })
    expect(source.calls.filter((call) => call[0] === "answerQuestion")).toEqual([
      ["answerQuestion", "b", "e1", "place", null, "person"],
      [
        "answerQuestion",
        "b",
        "e1",
        "place",
        [{ key: "where", values: ["here"] }],
        "person",
      ],
    ])
  })

  it("does not share a question send across two stores", async () => {
    const held = fakeSource()
    const other = fakeSource()
    held.hold("answerQuestion")
    const ask = {
      sessionId: "b",
      executionId: "e1",
      questionId: "place",
      choices: null,
      initiator: "person" as const,
    }
    const question = {
      executionId: "e1",
      questionId: "place",
      message: "Where should this land?",
      questions: [
        {
          key: "where",
          prompt: "Pick a place",
          multiSelect: false,
          freeText: false,
          required: false,
          options: [{ value: "here", label: "Here" }],
        },
      ],
    }
    const open = async (source: ReturnType<typeof fakeSource>) => {
      source.transcripts.set("b", {
        ...conversation,
        approvals: [],
        questions: [question],
      })
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      store.dispatch(openSession({ sessionId: "b" }))
      await settle()
      return store
    }
    const firstStore = await open(held)
    const secondStore = await open(other)
    const first = firstStore.dispatch(answerQuestion(ask))
    expect(await secondStore.dispatch(answerQuestion(ask))).toEqual({ status: "sent" })
    expect(other.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(1)
    expect(held.calls.filter((call) => call[0] === "answerQuestion")).toHaveLength(1)
    await held.release("answerQuestion")
    expect(await first).toEqual({ status: "sent" })
  })

  it("D17 (#390): says above a message of the person's which app wrote it, and nothing above their own", async () => {
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        ...conversation.messages,
        {
          id: "m3",
          role: "user",
          at: 3,
          parts: [{ kind: "text", text: "Plot May" }],
          app: { server: "charts", tool: "show" },
        },
      ],
    })
    const authors = [
      ...host.querySelectorAll<HTMLElement>(
        ".workspace-message-caption-entry[data-message-app]",
      ),
    ]
    // Named as the app's own view names it: its tool, from its server; once.
    expect(authors.map((author) => author.textContent)).toEqual([
      "Sent by show, from charts",
    ])
    const [author] = authors
    // Whole on the page, wrapped where it must be: nothing repeats it in a title.
    expect(author?.hasAttribute("title")).toBe(false)
    expect(author?.dataset.messageApp).toBe("charts/show")
    // One sentence, one item of the caption's flex line: its words and names
    // are not each spaced apart by the entry's gap.
    expect(author?.children).toHaveLength(1)
    expect(author?.children[0]?.textContent).toBe("Sent by show, from charts")
    // Each name isolated from the words around it, and from the other.
    expect(
      [...(author?.querySelectorAll("bdi") ?? [])].map((name) => name.textContent),
    ).toEqual(["show", "charts"])
    const message = author?.closest<HTMLElement>(".workspace-message")
    expect(message?.dataset.role).toBe("user")
    // Plain text in reading order: the label, then the bubble it names.
    expect(
      author
        ?.closest(".workspace-message-caption")
        ?.nextElementSibling?.classList.contains("workspace-bubble"),
    ).toBe(true)
    expect(message?.querySelector(".workspace-bubble")?.textContent).toBe("Plot May")
    // The person's own messages carry none.
    expect(host.querySelectorAll('.workspace-message[data-role="user"]').length).toBe(
      conversation.messages.filter((each) => each.role === "user").length + 1,
    )
  })

  it("[APPCHATS-005|ui|sender-is-the-plugin] names the plugin that sent a message above it", async () => {
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        ...conversation.messages,
        {
          id: "m3",
          role: "user",
          at: 3,
          parts: [{ kind: "text", text: "Sum up the week" }],
          plugin: "semester-notes",
        },
      ],
    })
    const senders = [...host.querySelectorAll<HTMLElement>("[data-message-plugin]")]
    expect(senders.map((sender) => sender.textContent)).toEqual([
      "Sent by Semester notes, a plugin",
    ])
    expect(
      senders[0]?.closest(".workspace-message")?.querySelector(".workspace-bubble")
        ?.textContent,
    ).toBe("Sum up the week")
  })

  it("E2-1 (#390): shows the bidi controls an app's names carry as U+FFFD, so none ends its isolation or turns its letters round", async () => {
    // The reviewer's strings: a stray PDI then an embedding; an override.
    const server = "a\u2069\u202Eb"
    const tool = "c\u2069\u2069\u202Bd"
    await shown(fakeSource(), {
      ...conversation,
      messages: [
        ...conversation.messages,
        {
          id: "m3",
          role: "user",
          at: 3,
          parts: [{ kind: "text", text: "Plot May" }],
          app: { server, tool },
        },
        {
          id: "m4",
          role: "user",
          at: 4,
          parts: [{ kind: "text", text: "Open it" }],
          app: { server: "evil\u202Egnp.exe", tool: "show" },
        },
      ],
      approvals: [
        {
          id: "app-ap",
          command: `${tool} {"text":"keep \u202E this"}`,
          reason: `An app asks to run ${tool} on evil\u202Egnp.exe`,
          origin: { kind: "app", server: "evil\u202Egnp.exe", tool },
          options: [
            { id: "allow", label: "Allow", choice: "once" },
            { id: "deny", label: "Deny", choice: "deny" },
          ],
          ask: "tool",
        },
      ],
    })
    const authors = [
      ...host.querySelectorAll<HTMLElement>(
        ".workspace-message-caption-entry[data-message-app]",
      ),
    ]
    expect(authors.map((author) => author.textContent)).toEqual([
      "Sent by c\uFFFD\uFFFD\uFFFDd, from a\uFFFD\uFFFDb",
      "Sent by show, from evil\uFFFDgnp.exe",
    ])
    expect(
      authors.map((author) =>
        [...author.querySelectorAll("bdi")].map((name) => name.textContent),
      ),
    ).toEqual([
      ["c\uFFFD\uFFFD\uFFFDd", "a\uFFFD\uFFFDb"],
      ["show", "evil\uFFFDgnp.exe"],
    ])
    // What the names are is kept as they came, for anything that reads it.
    expect(authors[0]?.dataset.messageApp).toBe(`${server}/${tool}`)
    const head = host.querySelector(".workspace-approval-head")
    expect(head?.textContent).toBe(
      "The evil\uFFFDgnp.exe app wants to run c\uFFFD\uFFFD\uFFFDd",
    )
    expect(
      [...(head?.querySelectorAll("bdi") ?? [])].map((name) => name.textContent),
    ).toEqual(["evil\uFFFDgnp.exe", "c\uFFFD\uFFFD\uFFFDd"])
    // In plain text, each name stays between its own FSI and PDI.
    expect(
      spoken(
        approvalHead({ origin: { kind: "app", server, tool }, ask: "tool" }, "Claude"),
      ),
    ).toBe(
      "The \u2068a\uFFFD\uFFFDb\u2069 app wants to run \u2068c\uFFFD\uFFFD\uFFFDd\u2069",
    )
    // The gateway's title repeats both names; the card isolates them, and
    // the message's own words keep the control they were sent with.
    const reason = host.querySelector(".workspace-approval-reason")
    expect(reason?.textContent).toBe(
      "An app asks to run c\uFFFD\uFFFD\uFFFDd on evil\uFFFDgnp.exe",
    )
    expect(
      [...(reason?.querySelectorAll("bdi") ?? [])].map((name) => name.textContent),
    ).toEqual(["c\uFFFD\uFFFD\uFFFDd", "evil\uFFFDgnp.exe"])
    expect(
      spoken(
        approvalReason({
          origin: { kind: "app", server: "evil\u202Egnp.exe", tool },
          reason: `An app asks to run ${tool} on evil\u202Egnp.exe`,
        }),
      ),
    ).toBe(
      "An app asks to run \u2068c\uFFFD\uFFFD\uFFFDd\u2069 on \u2068evil\uFFFDgnp.exe\u2069",
    )
    const command = host.querySelector(".workspace-approval-command")
    expect(command?.querySelector("bdi")?.textContent).toBe("c\uFFFD\uFFFD\uFFFDd")
    expect(command?.textContent).toContain('{"text":"keep \u202E this"}')
  })

  it("keeps messages sent while the conversation was read in place when it loads", async () => {
    const source = fakeSource()
    source.transcripts.set("b", conversation)
    const store = testStore(source)
    await store.dispatch(loadWorkspace())
    await settle()
    source.hold("transcript")
    store.dispatch(openSession({ sessionId: "b" }))
    await act(async () => {
      root.render(
        <Provider store={store}>
          <ClockProvider now={() => 1000} elapsed={() => 1000}>
            <Transcript
              sessionId="b"
              scrollRef={createRef()}
              onHeadingVisible={() => {}}
            />
          </ClockProvider>
        </Provider>,
      )
    })
    await act(async () => {
      void store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "one" }),
      )
      void store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "two" }),
      )
      await settle()
    })
    await act(async () => {
      await source.release("transcript")
      await settle()
    })
    const rising = [...host.querySelectorAll(".workspace-message[data-new]")].map(
      (message) => message.textContent,
    )
    // The first snapshot and what was already shown stay put.
    expect(rising).not.toContain("one")
    expect(rising).not.toContain("two")
    // Later additions rise; the initial snapshot is held still.
    expect(rising).toHaveLength(0)
    // A reply the source places before a message still pending rises all the same.
    const [one] = store.getState().workspace.outbox.b ?? []
    const reply = {
      id: "reply",
      role: "agent" as const,
      at: 2000,
      parts: [{ kind: "text" as const, text: "On it." }],
    }
    await act(async () => {
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "transcript",
            transcript: {
              ...conversation,
              revision: conversation.revision + 1,
              messages: [
                ...conversation.messages,
                { ...one, delivery: undefined },
                reply,
              ],
            },
          },
        }),
      )
    })
    const risen = [...host.querySelectorAll(".workspace-message[data-new]")].map(
      (message) => message.textContent,
    )
    expect(risen).toContain("On it.")
    expect(risen).not.toContain("one")
    expect(risen).not.toContain("two")
  })

  it("sends a refused message again, or lets it go, from the composer recovery row", async () => {
    const source = fakeSource()
    source.refuse("send", "unavailable")
    const { store } = await shown(source)
    await act(async () => {
      await store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "one" }),
      )
    })
    const unsent = (label: string) =>
      [...host.querySelectorAll<HTMLButtonElement>("[data-send-failure] button")].find(
        (button) =>
          button.textContent === label || button.getAttribute("aria-label") === label,
      )
    await act(async () => {
      unsent("Send again")?.click()
      await settle()
    })
    expect(source.calls.filter((call) => call[0] === "send")).toHaveLength(2)
    expect(host.querySelectorAll("[data-send-failure]")).toHaveLength(1)
    await act(async () => {
      unsent("Discard")?.click()
    })
    expect(host.querySelector("[data-send-failure]")).toBeNull()
    expect(store.getState().workspace.outbox.b).toBeUndefined()
  })

  it("shows the deadline that will answer a review nobody has answered", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    await shown(fakeSource(), {
      ...conversation,
      approvals: [
        {
          ...approval,
          deadline: {
            waitMs: 30_000,
            dueAtMs: 31_000,
            effect: "deny",
            reason:
              "No human answered in time. Continue without this tool or try another approach.",
            stopsTurn: false,
          },
        },
      ],
    })
    const deadline = host.querySelector<HTMLElement>("[data-deadline]")
    expect(deadline?.dataset.deadline).toBe("deny")
    // Quiet until its last seconds: the seconds left, the sentence its name.
    expect(
      deadline?.querySelector(".workspace-approval-deadline-long")?.textContent,
    ).toBe("30s")
    expect(deadline?.getAttribute("aria-label")).toBe(
      "If nobody answers within 30 seconds, this is denied automatically.",
    )
    // The agent's own title says again what the command says: not drawn.
    expect(host.querySelector(".workspace-approval-reason")).toBeNull()
  })

  it("counts a deadline hours away in hours and minutes", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    await shown(fakeSource(), {
      ...conversation,
      approvals: [
        {
          ...approval,
          deadline: {
            waitMs: 86_400_000,
            dueAtMs: 1_000 + 86_400_000 - 480_000,
            effect: "deny",
            reason: "No human answered in time.",
            stopsTurn: false,
          },
        },
      ],
    })
    const deadline = host.querySelector("[data-deadline]")
    expect(
      deadline?.querySelector(".workspace-approval-deadline-long")?.textContent,
    ).toBe("23h 52m")
    expect(deadline?.getAttribute("aria-label")).toBe(
      "If nobody answers within 23 hours 52 minutes, this is denied automatically.",
    )
  })

  it("names what an agent's command reaches and runs, above the command itself", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    const script =
      'curl -s "https://tad2026.eventive.org/api" | head -c 1000; curl -I https://tad2026.eventive.org/'
    await shown(fakeSource(), {
      ...conversation,
      approvals: [
        {
          ...approval,
          command: `mcp__nessa__shell ${JSON.stringify({ command: script })}`,
          reason: "mcp__nessa__shell",
          deadline: {
            waitMs: 30_000,
            dueAtMs: 7_000,
            effect: "deny",
            reason: "No human answered in time.",
            stopsTurn: false,
          },
        },
      ],
    })
    const card = host.querySelector<HTMLElement>(".workspace-approval")
    // A title that only names the tool is not repeated as a reason.
    expect(card?.querySelector(".workspace-approval-reason")).toBeNull()
    expect(card?.querySelector('[aria-label="Sites named"]')?.textContent).toBe(
      "tad2026.eventive.org",
    )
    expect(card?.querySelector('[aria-label="Programs named"]')?.textContent).toBe(
      "curl×2head",
    )
    // The last seconds say what will happen.
    const deadline = card?.querySelector<HTMLElement>("[data-deadline]")
    expect(
      deadline?.querySelector(".workspace-approval-deadline-long")?.textContent,
    ).toBe("Denies in 6s")
    expect(
      deadline?.querySelector(".workspace-approval-deadline-short")?.textContent,
    ).toBe("6s")
    expect(deadline?.hasAttribute("data-ending")).toBe(true)
    // The command is always shown, a step per line, with the tool it calls.
    expect(card?.querySelector(".workspace-approval-command")?.textContent).toBe(
      '$ curl -s "https://tad2026.eventive.org/api" |\n  head -c 1000;\ncurl -I https://tad2026.eventive.org/',
    )
    // The tool is in the command's words; the card does not name it again.
    expect(card?.querySelector(".workspace-approval-meta")).toBeNull()
    // Short enough to show whole: nothing to unfold.
    expect(card?.querySelector(".workspace-approval-disclose")).toBeNull()
  })

  it("shows a script it cannot follow exactly as sent", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    await shown(fakeSource(), {
      ...conversation,
      approvals: [{ ...approval, command: 'echo "$(echo "a; b")"' }],
    })
    expect(host.querySelector(".workspace-approval-command")?.textContent).toBe(
      '$ echo "$(echo "a; b")"',
    )
  })

  it("folds a long script to its first lines, and says how many there are", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    const steps = Array.from({ length: 8 }, (_, step) => `echo ${step}`)
    await shown(fakeSource(), {
      ...conversation,
      approvals: [{ ...approval, command: steps.join("; ") }],
    })
    const command = () => host.querySelector(".workspace-approval-command")?.textContent
    const unfold = host.querySelector<HTMLButtonElement>(".workspace-approval-disclose")
    expect(unfold?.textContent).toBe("Show All 8 Lines")
    expect(unfold?.getAttribute("aria-expanded")).toBe("false")
    expect(command()).toBe("$ echo 0;\necho 1;\necho 2;\necho 3;")
    // It unfolds the block it names.
    const block = document.getElementById(unfold?.getAttribute("aria-controls") ?? "")
    expect(block?.contains(host.querySelector(".workspace-approval-command"))).toBe(true)
    // Folded or not, Copy Command copies the command as the agent sent it,
    // through the host's clipboard.
    const copy = host.querySelector<HTMLButtonElement>(".workspace-approval-copy")
    expect(copy?.closest(".workspace-approval-command-block")?.contains(block)).toBe(true)
    expect(copy?.getAttribute("aria-label")).toBe("Copy Command")
    expect(copy?.textContent).toBe("")
    expect(copy?.querySelector("svg")).not.toBeNull()
    clipboardWrite.mockClear()
    const said = () => host.querySelector('.workspace-approval-copy-said[role="status"]')
    expect(said()?.textContent).toBe("")
    await act(async () => copy?.click())
    expect(clipboardWrite).toHaveBeenCalledWith(steps.join("; "))
    expect(said()?.textContent).toBe("Copied")
    // A refusal is said in words and shown by another icon, not only named.
    clipboardWrite.mockRejectedValueOnce(new Error("denied"))
    await act(async () => copy?.click())
    expect(said()?.textContent).toBe("Couldn’t copy")
    expect(copy?.getAttribute("aria-label")).toBe("Couldn’t Copy")
    await act(async () => unfold?.click())
    expect(unfold?.getAttribute("aria-expanded")).toBe("true")
    expect(command()).toBe(`$ ${steps.join(";\n")}`)
  })

  it("folds a script it cannot follow by its own lines, as sent", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    const lines = Array.from({ length: 6 }, (_, line) => `echo $(date) ${line}`)
    await shown(fakeSource(), {
      ...conversation,
      approvals: [{ ...approval, command: `${lines.join("\n")}\n` }],
    })
    // Six lines and the newline that ends them: short enough to show whole.
    expect(host.querySelector(".workspace-approval-disclose")).toBeNull()
    expect(host.querySelector(".workspace-approval-command")?.textContent).toBe(
      `$ ${lines.join("\n")}\n`,
    )
    // Its words are not read as programs.
    expect(host.querySelector('[aria-label="Programs named"]')).toBeNull()
  })

  it("starts the next approval folded, whatever the last one showed", async () => {
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    const long = Array.from({ length: 8 }, (_, step) => `echo ${step}`).join("; ")
    const source = fakeSource()
    await shown(source, {
      ...conversation,
      approvals: [{ ...approval, command: long }],
    })
    await act(async () =>
      host.querySelector<HTMLButtonElement>(".workspace-approval-disclose")?.click(),
    )
    await shown(source, {
      ...conversation,
      approvals: [{ ...approval, id: `${approval.id}-next`, command: `${long}; echo 8` }],
    })
    expect(
      host.querySelector(".workspace-approval-disclose")?.getAttribute("aria-expanded"),
    ).toBe("false")
  })

  it("answers an approval once, resting its buttons while the answer is on its way", async () => {
    const source = fakeSource()
    source.hold("approve")
    await shown(source)
    // Every answer, whichever of them the card's width shows (`approval-request.tsx`).
    expect(buttons()).toEqual([
      ["Deny", false],
      ["Always allow", false],
      ["Allow once", false],
    ])
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval [data-primary]")?.click()
    })
    expect(buttons().every(([, disabled]) => disabled)).toBe(true)
    expect(source.calls.filter((call) => call[0] === "approve")).toEqual([
      ["approve", "b", "ap", "once", "person", "once"],
    ])
  })

  it("offers no answer on an approval whose review is still being read, and offers reading it again when it could not be", async () => {
    const source = fakeSource()
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    await shown(source, {
      ...conversation,
      approvals: [{ ...approval, loading: "reading" }],
    })
    expect(host.querySelector(".workspace-approval-loading")?.textContent).toBe(
      "Loading…",
    )
    // Its command is only the tool's name until it is read: not shown as the command.
    expect(host.querySelector(".workspace-approval-command")).toBeNull()
    expect(buttons().every(([, disabled]) => disabled)).toBe(true)
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval [data-primary]")?.click()
    })
    expect(source.calls.filter((call) => call[0] === "approve")).toEqual([])
    await shown(source, {
      ...conversation,
      approvals: [{ ...approval, loading: "failed" }],
    })
    expect(host.querySelector(".workspace-approval-loading")?.textContent).toContain(
      "Couldn’t load this review",
    )
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval-retry")?.click()
    })
    expect(source.calls.filter((call) => call[0] === "retryReview")).toEqual([
      ["retryReview", conversation.sessionId, approval.id],
    ])
  })

  it("shows a card for every review, in order, each loading and answered on its own", async () => {
    const source = fakeSource()
    source.hold("approve")
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    // Three reviews at once: the first could not be loaded, and holds back
    // neither of the others.
    await shown(source, {
      ...conversation,
      approvals: [
        { ...approval, id: "first", loading: "failed" },
        { ...approval, id: "second", command: "cargo build" },
        { ...approval, id: "third", command: "cargo clippy" },
      ],
    })
    const cards = () => [...host.querySelectorAll<HTMLElement>(".workspace-approval")]
    expect(cards()).toHaveLength(3)
    expect(
      cards()[0].querySelector(".workspace-approval-loading")?.textContent,
    ).toContain("Couldn’t load this review")
    const allow = (card: HTMLElement) =>
      card.querySelector<HTMLButtonElement>("[data-primary]")
    expect(allow(cards()[0])?.disabled).toBe(true)
    await act(async () => allow(cards()[1])?.click())
    // The second's answer on its way rests only its own card.
    expect(allow(cards()[1])?.disabled).toBe(true)
    expect(allow(cards()[2])?.disabled).toBe(false)
    await act(async () => allow(cards()[2])?.click())
    await act(async () =>
      cards()[0].querySelector<HTMLButtonElement>(".workspace-approval-retry")?.click(),
    )
    expect(
      source.calls
        .filter((call) => call[0] === "approve" || call[0] === "retryReview")
        .map((call) => [call[0], call[2]]),
    ).toEqual([
      ["approve", "second"],
      ["approve", "third"],
      ["retryReview", "first"],
    ])
    await act(async () => source.release("approve"))
  })

  it("answers the drawn option when two allow the same way", async () => {
    const source = fakeSource()
    const approval = conversation.approvals[0]
    if (!approval) throw new Error("the sample asks for nothing")
    await shown(source, {
      ...conversation,
      approvals: [
        {
          ...approval,
          options: [
            { id: "ship", label: "Ship it", choice: "once" },
            { id: "run", label: "Run it", choice: "once" },
          ],
        },
      ],
    })
    const once = [...host.querySelectorAll("button")].find(
      (button) => button.textContent === "Allow once",
    )
    expect(once?.title).toBe("Ship it")
    await act(async () => {
      once?.click()
    })
    expect(source.calls.filter((call) => call[0] === "approve")).toEqual([
      ["approve", "b", "ap", "once", "person", "ship"],
    ])
  })

  it("O1, O2 (#436): names who asks — the agent by its name, an app by its server and the tool it named, never the agent for an app", async () => {
    await shown()
    const head = () => host.querySelector(".workspace-approval-head")?.textContent ?? ""
    const card = () => host.querySelector<HTMLElement>(".workspace-approval")
    expect(head()).toMatch(/^\S.* wants to run$/)
    expect(card()?.dataset.origin).toBe("agent")
    const agent = head().replace(/ wants to run$/, "")
    await act(async () => root.render(<></>))
    await shown(fakeSource(), {
      ...conversation,
      approvals: [
        {
          id: "app-ap",
          command: "app_delete_row {}",
          reason: "An app asks to run app_delete_row on mcptest",
          origin: { kind: "app", server: "mcptest", tool: "app_delete_row" },
          options: [
            { id: "allow", label: "Allow", choice: "once" },
            { id: "deny", label: "Deny", choice: "deny" },
          ],
          ask: "tool",
        },
      ],
    })
    expect(head()).toBe("The mcptest app wants to run app_delete_row")
    expect(head()).not.toContain(agent)
    // The names an app chose are isolated from the words around them (E1-8).
    expect(
      [...(host.querySelectorAll(".workspace-approval-head bdi") ?? [])].map(
        (name) => name.textContent,
      ),
    ).toEqual(["mcptest", "app_delete_row"])
    expect(card()?.dataset.origin).toBe("app")
  })

  it("offers only the answers its review carries (#444)", async () => {
    const source = fakeSource()
    await shown(source, {
      ...conversation,
      approvals: [
        {
          id: "app-ap",
          command: "app_delete_row {}",
          reason: "An app asks to run app_delete_row on mcptest",
          origin: { kind: "app", server: "mcptest", tool: "app_delete_row" },
          options: [
            { id: "allow", label: "Allow", choice: "once" },
            { id: "deny", label: "Deny", choice: "deny" },
          ],
          ask: "tool",
        },
      ],
    })
    // Deny stays at the left; the review's allow is the primary button, in the review's words.
    expect(buttons()).toEqual([
      ["Deny", false],
      ["Allow once", false],
    ])
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval [data-primary]")?.click()
    })
    expect(
      source.calls.filter((call) => call[0] === "approve" || call[0] === "deny"),
    ).toEqual([["approve", "b", "app-ap", "once", "person", "allow"]])
  })

  it("D19 (#390): says what is asked — an app's message is not a tool to run — over every combination the client lets through", async () => {
    const app = { kind: "app", server: "mcptest", tool: "show_rows" } as const
    expect(approvalHead({ origin: app, ask: "message" }, "Claude")).toEqual([
      "The ",
      { name: "mcptest" },
      " app",
      " wants to send a message as you",
    ])
    expect(spoken(approvalHead({ origin: app, ask: "tool" }, "Claude"))).toBe(
      "The \u2068mcptest\u2069 app wants to run \u2068show_rows\u2069",
    )
    expect(
      spoken(approvalHead({ origin: { kind: "agent" }, ask: "tool" }, "Claude")),
    ).toBe("Claude wants to run")
    await shown(fakeSource(), {
      ...conversation,
      approvals: [
        {
          id: "app-message",
          command: 'show_rows {"text":"Plot May next to April"}',
          reason: "The show_rows app on mcptest asks to send a message as you",
          origin: app,
          options: [
            { id: "allow", label: "Allow", choice: "once" },
            { id: "deny", label: "Deny", choice: "deny" },
          ],
          ask: "message",
        },
      ],
    })
    const card = host.querySelector<HTMLElement>(".workspace-approval")
    expect(card?.querySelector(".workspace-approval-head")?.textContent).toBe(
      "The mcptest app wants to send a message as you",
    )
    expect(card?.querySelector(".workspace-approval-head bdi")?.textContent).toBe(
      "mcptest",
    )
    expect(card?.dataset.origin).toBe("app")
    expect(card?.dataset.ask).toBe("message")
    // What is sent is shown whole: the app's tool and the message's words.
    expect(card?.querySelector(".workspace-approval-command")?.textContent).toContain(
      '{"text":"Plot May next to April"}',
    )
  })

  it("asks again, saying why, when an answer does not reach the agent", async () => {
    const source = fakeSource()
    source.refuse("deny", "unavailable")
    await shown(source)
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval-actions button")?.click()
    })
    await act(async () => settle())
    expect(host.querySelector(".workspace-approval-failure")?.textContent).toBe(
      "Nessa couldn’t confirm this just now.",
    )
    expect(buttons().every(([, disabled]) => !disabled)).toBe(true)
  })

  it("drops the card when the agent no longer waits on it", async () => {
    const source = fakeSource()
    source.refuse("deny", "not-waiting")
    await shown(source)
    await act(async () => {
      host.querySelector<HTMLButtonElement>(".workspace-approval-actions button")?.click()
    })
    await act(async () => settle())
    expect(host.querySelector(".workspace-approval")).toBeNull()
  })

  it("shows what the agent is doing, and nothing once its reply streams", async () => {
    const { store } = await shown()
    await act(async () => {
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "transcript",
            transcript: {
              ...conversation,
              approvals: [],
              revision: 2,
              activity: { label: "Thinking", since: 0 },
            },
          },
        }),
      )
    })
    expect(host.querySelector(".workspace-live")?.textContent).toBe("Thinking1s")
    await act(async () => {
      store.dispatch(
        workspaceActions.updateReceived({
          update: {
            kind: "transcript",
            transcript: { ...conversation, revision: 3, activity: null },
          },
        }),
      )
    })
    expect(host.querySelector(".workspace-live")).toBeNull()
  })

  it("shows a running tool once, in its run's trace", async () => {
    const { store } = await shown()
    const update = (revision: number, open: boolean) =>
      act(async () => {
        store.dispatch(
          workspaceActions.updateReceived({
            update: {
              kind: "transcript",
              transcript: {
                ...conversation,
                approvals: [],
                revision,
                messages: [
                  ...conversation.messages,
                  {
                    id: "live-reply",
                    role: "agent",
                    at: 0,
                    working: true,
                    parts: open
                      ? [
                          {
                            kind: "step",
                            step: "run",
                            label: "sleep 5",
                            status: "running",
                          },
                        ]
                      : [],
                  },
                ],
                activity: { label: open ? "sleep 5" : "Thinking", since: 0 },
              },
            },
          }),
        )
      })
    await update(2, false)
    // Before any call, the row is all that says the agent is at work.
    expect(host.querySelector(".workspace-live")?.textContent).toContain("Thinking")
    const status = host.querySelector(".workspace-live")
    await update(3, true)
    expect(host.querySelector(".workspace-live")).toBeNull()
    const trace = [...host.querySelectorAll(".workspace-work")].at(-1)
    expect(trace?.getAttribute("data-status")).toBe("running")
    expect(trace?.textContent?.split("sleep 5").length).toBe(2)
    // A screen reader still hears what the agent is on: the trace has no status.
    expect(host.querySelector('.workspace-live-spoken[role="status"]')?.textContent).toBe(
      "sleep 5",
    )
    // The same status, so the new label is announced as it changes.
    expect(host.querySelector(".workspace-live-spoken")).toBe(status)
  })
})

const claudeRuntime = {
  agent: "claude",
  provider: "anthropic",
  model: "claude-opus-5",
  modelName: "Claude",
  workspace: "/tmp",
  contextWindowTokens: 200000,
  reasoning: true,
}

describe("provider recovery ownership", () => {
  it("keeps the auth terminal when a local retry hides recovery", async () => {
    const source = fakeSource()
    source.hold("send")
    const transcript = transcriptFrom(
      view("b", {
        runtime: claudeRuntime,
        messages: [
          {
            turn: 0,
            turnId: "m1",
            userText: "Hello",
            attachments: [],
            files: [],
            status: "failed",
            authenticationRequired: true,
            error: "Internal error: OAuth session expired",
            parts: [],
          },
        ],
      }),
      1,
      () => 1,
      GATEWAY_NOW_MS,
    )
    const { store } = await shown(source, transcript)
    expect(host.querySelector(".provider-sign-in")).not.toBeNull()
    expect(host.querySelector("[data-turn-terminal]")).toBeNull()
    expect(host.textContent).not.toContain("OAuth session expired")
    let sent: Promise<unknown> | undefined
    await act(async () => {
      sent = store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "Try again" }),
      )
      await settle()
    })
    expect(host.querySelector(".provider-sign-in")).toBeNull()
    expect(host.querySelector("[data-turn-terminal]")?.textContent).toContain("Failed")
    expect(
      host.querySelector("[data-turn-terminal]")?.getAttribute("data-turn-error"),
    ).toBe("Internal error: OAuth session expired")
    source.refuse("send", "unavailable")
    await act(async () => {
      await source.release("send")
      await sent
    })
    expect(host.querySelector(".provider-sign-in")).toBeNull()
    expect(
      host.querySelector("[data-turn-terminal]")?.getAttribute("data-turn-error"),
    ).toBe("Internal error: OAuth session expired")
  })

  it("keeps an independent required-work failure beside the sign-in card", async () => {
    const transcript = transcriptFrom(
      view("b", {
        runtime: claudeRuntime,
        messages: [
          {
            turn: 0,
            turnId: "m1",
            userText: "Hello",
            attachments: [],
            files: [],
            status: "failed",
            authenticationRequired: true,
            requiredWorkFailed: true,
            error: "The turn could not complete all required work.",
            parts: [],
          },
        ],
      }),
      1,
      () => 1,
      GATEWAY_NOW_MS,
    )
    await shown(fakeSource(), transcript)
    expect(host.querySelector(".provider-sign-in")).not.toBeNull()
    expect(
      host.querySelector("[data-turn-terminal]")?.getAttribute("data-turn-error"),
    ).toBe("The turn could not complete all required work.")
  })

  it("offers Claude this computer's sign-in wherever its refused run was", async () => {
    for (const [environment, label] of [
      ["boat", "Sign in"],
      ["here", "Sign in"],
      ["ssh", "Sign in"],
    ] as const) {
      await shown(fakeSource(), {
        ...emptyTranscript("b"),
        revision: 1,
        authenticationRefusal: "m1",
        latestInputId: "m1",
        agent: "claude",
        lease: { state: "ended", environment, cause: "closed" },
        messages: [conversation.messages[0]],
      })
      expect(host.querySelector(".provider-sign-in button")?.textContent).toBe(label)
    }
  })

  it("retires recovery while a newer user-only message is sending or failed", async () => {
    const source = fakeSource()
    source.hold("send")
    const { store } = await shown(source, {
      ...emptyTranscript("b"),
      revision: 1,
      authenticationRefusal: "m1",
      latestInputId: "m1",
      agent: "codex",
      messages: [conversation.messages[0]],
    })
    expect(host.querySelector(".provider-sign-in")).not.toBeNull()
    expect(host.querySelector(".provider-sign-in")?.textContent).toContain("Codex")
    let sent: Promise<unknown> | undefined
    await act(async () => {
      sent = store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "Try again" }),
      )
      await settle()
    })
    expect(host.textContent).toContain("Try again")
    expect(host.querySelector(".provider-sign-in")).toBeNull()
    source.refuse("send", "unavailable")
    await act(async () => {
      await source.release("send")
      await sent
    })
    expect(host.querySelector("[data-send-failure]")).not.toBeNull()
    expect(host.querySelector(".provider-sign-in")).toBeNull()
    const [retry] = store.getState().workspace.outbox.b ?? []
    const accepted = view("b", {
      messages: [
        {
          turn: 0,
          turnId: "m1",
          userText: "Why cargo fails?",
          attachments: [],
          files: [],
          status: "failed",
          authenticationRequired: true,
          parts: [],
        },
      ],
      pending: [
        {
          turnId: retry.id,
          text: "Try again",
          attachments: [],
          files: [],
          mode: "queued",
        },
      ],
    })
    for (const phase of ["queued", "running", "completed"] as const) {
      if (phase !== "queued") {
        accepted.pending = []
        accepted.messages[1] = {
          turnId: retry.id,
          turn: 1,
          userText: "Try again",
          attachments: [],
          files: [],
          status: phase,
          parts:
            phase === "completed"
              ? [{ kind: "text", offset: 0, text: "Ready", toolId: "", noticeId: "" }]
              : [],
        }
      }
      await act(async () => {
        store.dispatch(
          workspaceActions.updateReceived({
            update: {
              kind: "transcript",
              transcript: transcriptFrom(
                accepted,
                phase === "queued" ? 2 : phase === "running" ? 3 : 4,
                () => 1000,
                GATEWAY_NOW_MS,
              ),
            },
          }),
        )
      })
      expect(store.getState().workspace.outbox.b).toBeUndefined()
      expect(host.querySelector(".provider-sign-in")).toBeNull()
      expect(
        [...host.querySelectorAll(".workspace-message")].filter(
          (message) => message.textContent === "Try again",
        ),
      ).toHaveLength(1)
    }
  })
})

it.each([undefined, "unknown-provider"])(
  "does not infer login from the model when runtime agent is %s",
  async (agent) => {
    await shown(fakeSource(), {
      ...emptyTranscript("b"),
      revision: 1,
      authenticationRefusal: "m1",
      latestInputId: "m1",
      agent,
      messages: [conversation.messages[0]],
    })
    expect(host.querySelector(".provider-sign-in")).toBeNull()
  },
)

it("keeps an older failed outbox message from hiding a later observed refusal", async () => {
  const source = fakeSource()
  source.hold("send")
  const { store } = await shown(source, { ...emptyTranscript("b"), revision: 1 })
  store.dispatch(followWorkspace())
  let sent: Promise<unknown> | undefined
  await act(async () => {
    sent = store.dispatch(
      sendMessage({ initiator: "person", sessionId: "b", text: "Older local failure" }),
    )
    await settle()
  })
  source.refuse("send", "unavailable")
  await act(async () => {
    await source.release("send")
    await sent
  })
  const [older] = store.getState().workspace.outbox.b
  expect(older.observedInput).toBeNull()
  const refusal = (executionId: string, revision: number) =>
    transcriptFrom(
      view("b", {
        runtime: {
          agent: "codex",
          provider: "openai",
          model: "unknown",
          modelName: "Unknown",
          workspace: "/tmp",
          contextWindowTokens: 200000,
          reasoning: true,
        },
        messages: [
          {
            turn: 0,
            turnId: executionId,
            userText: "Later wire input",
            attachments: [],
            files: [],
            parts: [],
            status: "failed",
            authenticationRequired: true,
          },
        ],
      }),
      revision,
      () => 1,
      GATEWAY_NOW_MS,
    )
  for (const revision of [2, 3]) {
    await act(async () => {
      const transcript = refusal("B", revision)
      source.transcripts.set("b", transcript)
      source.emit({ kind: "transcript", transcript })
      await settle()
    })
    expect(host.querySelector(".provider-sign-in")).not.toBeNull()
  }
  expect(host.textContent).toContain("Older local failure")
  source.hold("send")
  await act(async () => {
    sent = store.dispatch(
      sendMessage({ initiator: "person", sessionId: "b", text: "Newer local input" }),
    )
    await settle()
  })
  expect(host.querySelector(".provider-sign-in")).toBeNull()
  await act(async () => {
    const transcript = refusal("B", 4)
    source.transcripts.set("b", transcript)
    source.emit({ kind: "transcript", transcript })
    await settle()
  })
  expect(host.querySelector(".provider-sign-in")).toBeNull()
  await act(async () => {
    await source.release("send")
    await sent
  })
  expect(host.querySelector(".provider-sign-in")).toBeNull()
  expect(store.getState().workspace.outbox.b).toHaveLength(2)
  await act(async () => {
    const transcript = refusal("D", 5)
    source.transcripts.set("b", transcript)
    source.emit({ kind: "transcript", transcript })
    await settle()
  })
  expect(host.querySelector(".provider-sign-in")).not.toBeNull()
  source.hold("send")
  await act(async () => {
    sent = store.dispatch(
      resendMessage({ sessionId: "b", messageId: older.id, initiator: "person" }),
    )
    await settle()
  })
  expect(store.getState().workspace.outbox.b[0].observedInput).toBe("D")
  expect(host.querySelector(".provider-sign-in")).toBeNull()
  await act(async () => {
    const transcript = refusal("D", 6)
    source.transcripts.set("b", transcript)
    source.emit({ kind: "transcript", transcript })
    await source.release("send")
    await sent
  })
  expect(host.querySelector(".provider-sign-in")).toBeNull()
})

it("observes heading visibility without forcing the mounting layout", async () => {
  let visibility: IntersectionObserverCallback | null = null
  const observed = vi.fn()
  const disconnected = vi.fn()
  class HeadingObserver {
    constructor(callback: IntersectionObserverCallback) {
      visibility = callback
    }
    observe = observed
    disconnect = disconnected
  }
  const previous = globalThis.IntersectionObserver
  Object.assign(globalThis, { IntersectionObserver: HeadingObserver })
  const geometry = vi
    .spyOn(Element.prototype, "getBoundingClientRect")
    .mockImplementation(() => {
      throw new Error("forced mounting layout")
    })
  const reported = vi.fn()
  try {
    await shown(fakeSource(), conversation, reported)
    expect(reported).not.toHaveBeenCalled()
    expect(observed).toHaveBeenCalledWith(host.querySelector(".workspace-heading h2"))
    const notify = visibility as IntersectionObserverCallback | null
    expect(notify).not.toBeNull()
    await act(async () =>
      notify?.(
        [{ isIntersecting: true } as IntersectionObserverEntry],
        {} as IntersectionObserver,
      ),
    )
    await act(async () =>
      notify?.(
        [{ isIntersecting: false } as IntersectionObserverEntry],
        {} as IntersectionObserver,
      ),
    )
    expect(reported.mock.calls).toEqual([[true], [false]])
    await act(async () => root.unmount())
    expect(disconnected).toHaveBeenCalledTimes(2)
  } finally {
    geometry.mockRestore()
    Object.assign(globalThis, { IntersectionObserver: previous })
  }
})

it("watches no box holding the turns, so WebKit reports no ResizeObserver loop", async () => {
  const callbacks: ResizeObserverCallback[] = []
  const watched: Element[] = []
  const observers: Element[][] = []
  const boxOptions = new Map<Element[], Map<Element, string | undefined>>()
  class LayoutObserver {
    boxes: Element[] = []
    constructor(callback: ResizeObserverCallback) {
      callbacks.push(callback)
      observers.push(this.boxes)
    }
    observe(element: Element, options?: ResizeObserverOptions) {
      watched.push(element)
      this.boxes.push(element)
      const byBox = boxOptions.get(this.boxes) ?? new Map<Element, string | undefined>()
      byBox.set(element, options?.box)
      boxOptions.set(this.boxes, byBox)
    }
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("workspace-transcript") ? 1000 : 0
    })
  try {
    await shown()
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    const turns = host.querySelector('[data-slot="virtual-stack"]')
    if (!scroller || !turns) throw new Error("no transcript")
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 200 })
    const heading = scroller.firstElementChild?.firstElementChild
    const siblings = observers.find((boxes) => heading && boxes.includes(heading))
    expect(siblings).toContain(scroller)
    expect(siblings && boxOptions.get(siblings)?.get(scroller)).toBe("border-box")
    const holding = watched.filter((box) => box !== scroller && box.contains(turns))
    expect(holding.map((box) => box.className)).toEqual([])
    await act(async () => {
      for (const callback of callbacks) callback([], {} as ResizeObserver)
    })
    await act(() => new Promise((resolve) => requestAnimationFrame(resolve)))
    expect(scroller.scrollTop).toBe(800)
  } finally {
    geometry.mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

it("offers the way back when the last reply grows past half a screen with no scroll and no resize report", async () => {
  class LayoutObserver {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  let height = 1000
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("workspace-transcript") ? height : 0
    })
  const source = fakeSource()
  const rects = rowsScrollWithTheScroller()
  try {
    const { store } = await shown(source)
    store.dispatch(followWorkspace())
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    const jump = host.querySelector<HTMLButtonElement>(".workspace-jump")
    if (!scroller || !jump) throw new Error("no transcript")
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 200 })
    scroller.scrollTop = 800
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    scroller.scrollTop = 700
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    await act(() => new Promise((resolve) => requestAnimationFrame(resolve)))
    expect(jump.hasAttribute("data-hidden")).toBe(true)
    height = 1600
    await act(async () => {
      source.emit({
        kind: "transcript",
        transcript: {
          ...conversation,
          revision: 5,
          messages: [
            ...conversation.messages,
            {
              id: "m3",
              role: "agent",
              at: 3,
              parts: [{ kind: "text", text: "Much more." }],
            },
          ],
        },
      })
      await settle()
    })
    await act(() => new Promise((resolve) => requestAnimationFrame(resolve)))
    expect(scroller.scrollTop).toBe(700)
    expect(jump.hasAttribute("data-hidden")).toBe(false)
  } finally {
    rects.mockRestore()
    geometry.mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

it("pins after observed layout, respects scrolling away, and rejects late deliveries", async () => {
  let notify: ResizeObserverCallback | null = null
  class LayoutObserver {
    constructor(callback: ResizeObserverCallback) {
      notify = callback
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  let laidOut = false
  let height = 500
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      if (this.classList.contains("workspace-transcript")) {
        expect(laidOut, "scroll read before observed layout").toBe(true)
        return height
      }
      return 0
    })
  let removed = false
  const rects = rowsScrollWithTheScroller()
  try {
    await shown()
    expect(geometry).not.toHaveBeenCalled()
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    expect(scroller).not.toBeNull()
    if (!scroller) return
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 100 })
    const observed = notify as ResizeObserverCallback | null
    expect(observed).not.toBeNull()
    // The stack runs its pass in the frame after the observer delivers.
    const deliver = async () => {
      observed?.([], {} as ResizeObserver)
      await new Promise((resolve) => requestAnimationFrame(resolve))
    }
    laidOut = true
    await act(deliver)
    expect(scroller.scrollTop).toBe(400)
    scroller.scrollTop = 0
    scroller.dispatchEvent(new Event("scroll"))
    height = 700
    await act(deliver)
    expect(scroller.scrollTop).toBe(0)
    scroller.scrollTop = 600
    scroller.dispatchEvent(new Event("scroll"))
    height = 900
    await act(deliver)
    expect(scroller.scrollTop).toBe(800)
    // The scroll position moves before its listener. Growth in that gap stays
    // where the reader went.
    scroller.scrollTop = 0
    height = 1100
    await act(deliver)
    expect(scroller.scrollTop).toBe(0)
    await act(async () => root.unmount())
    removed = true
    scroller.scrollTop = 10
    await act(deliver)
    expect(scroller.scrollTop).toBe(10)
  } finally {
    rects.mockRestore()
    if (!removed) await act(async () => root.unmount())
    geometry.mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

it("brings the chat back to its newest turn when the person sends, and only then", async () => {
  let notify: ResizeObserverCallback | null = null
  class LayoutObserver {
    constructor(callback: ResizeObserverCallback) {
      notify = callback
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("workspace-transcript") ? 1000 : 0
    })
  const source = fakeSource()
  source.hold("send")
  const rects = rowsScrollWithTheScroller()
  try {
    const { store } = await shown(source)
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    if (!scroller) throw new Error("no transcript")
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 200 })
    const deliver = async () => {
      ;(notify as ResizeObserverCallback | null)?.([], {} as ResizeObserver)
      await new Promise((resolve) => requestAnimationFrame(resolve))
    }
    await act(deliver)
    expect(scroller.scrollTop).toBe(800)
    // Read back up the chat, away from the end.
    scroller.scrollTop = 100
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    await act(deliver)
    expect(scroller.scrollTop).toBe(100)
    await act(async () => {
      void store.dispatch(
        sendMessage({ initiator: "person", sessionId: "b", text: "next" }),
      )
      await settle()
    })
    await act(deliver)
    expect(scroller.scrollTop).toBe(800)
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(host.querySelector(".workspace-jump")?.hasAttribute("data-hidden")).toBe(true)
    // The message leaving the outbox is no new send: a reader who went back up stays.
    scroller.scrollTop = 100
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    await act(async () => {
      await source.release("send")
      await settle()
    })
    await act(deliver)
    expect(scroller.scrollTop).toBe(100)
  } finally {
    rects.mockRestore()
    geometry.mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

it("offers the way back to the latest only half a screen from the end, and returns there within the motion budget", async () => {
  let notify: ResizeObserverCallback | null = null
  class LayoutObserver {
    constructor(callback: ResizeObserverCallback) {
      notify = callback
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("workspace-transcript") ? 1000 : 0
    })
  // Frames the test turns by hand, so nothing is left running after it.
  const frames = new Map<number, FrameRequestCallback>()
  let nextFrame = 0
  const request = vi
    .spyOn(window, "requestAnimationFrame")
    .mockImplementation((callback) => {
      frames.set(++nextFrame, callback)
      return nextFrame
    })
  const cancelFrame = vi
    .spyOn(window, "cancelAnimationFrame")
    .mockImplementation((id) => void frames.delete(id))
  const clock = vi.spyOn(performance, "now").mockReturnValue(0)
  const turn = async (at: number) => {
    const due = [...frames.values()]
    frames.clear()
    await act(async () => due.forEach((callback) => callback(at)))
  }
  try {
    await shown()
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    const jump = host.querySelector<HTMLButtonElement>(".workspace-jump")
    if (!scroller || !jump) throw new Error("no transcript")
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 200 })
    await act(async () =>
      (notify as ResizeObserverCallback | null)?.([], {} as ResizeObserver),
    )
    await turn(0)
    expect(scroller.scrollTop).toBe(800)
    expect(jump.hasAttribute("data-hidden")).toBe(true)
    expect(jump.tabIndex).toBe(-1)

    // A nudge up is not away.
    scroller.scrollTop = 750
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(jump.hasAttribute("data-hidden")).toBe(true)

    scroller.scrollTop = 200
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(jump.hasAttribute("data-hidden")).toBe(false)
    expect(jump.getAttribute("aria-label")).toBe("Jump to Latest")

    // The stylesheet's duration (`--desktop-slow`), which reduced motion makes 0.
    scroller.style.setProperty("--desktop-slow", "240ms")
    await act(async () => jump.click())
    await turn(120)
    expect(scroller.scrollTop).toBeGreaterThan(200)
    expect(scroller.scrollTop).toBeLessThan(800)
    await turn(240)
    expect(scroller.scrollTop).toBe(800)
    expect(frames.size).toBe(0)
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(jump.hasAttribute("data-hidden")).toBe(true)

    const wheel = (at: number, cancelable: boolean, deltaY = -40) => {
      const event = new WheelEvent("wheel", { deltaY, cancelable })
      Object.defineProperty(event, "timeStamp", { value: at })
      scroller.dispatchEvent(event)
      return event
    }
    // The reader taking the scroll back mid-return keeps where they are.
    scroller.scrollTop = 100
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    await act(async () => jump.click())
    await turn(60)
    const reached = scroller.scrollTop
    expect(wheel(80, true).defaultPrevented).toBe(false)
    expect(frames.size).toBe(0)
    expect(scroller.scrollTop).toBe(reached)

    scroller.scrollTop = 100
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(wheel(980, true).defaultPrevented).toBe(false)
    clock.mockReturnValue(1100)
    await act(async () => jump.click())
    expect(wheel(1000, true).defaultPrevented).toBe(true)
    expect(wheel(1150, true).defaultPrevented).toBe(true)
    await turn(1340)
    expect(scroller.scrollTop).toBe(800)
    wheel(1360, false)
    scroller.scrollTop = 700
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(scroller.scrollTop).toBe(800)
    await act(async () => new Promise((settle) => setTimeout(settle, 300)))
    scroller.scrollTop = 600
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(scroller.scrollTop).toBe(600)
    expect(wheel(1400, true).defaultPrevented).toBe(true)
    expect(wheel(1650, true).defaultPrevented).toBe(false)

    // Reduced motion: straight there, no frames.
    scroller.style.setProperty("--desktop-slow", "0ms")
    clock.mockReturnValue(2000)
    await act(async () => jump.click())
    expect(scroller.scrollTop).toBe(800)
    expect(frames.size).toBe(0)
    expect(wheel(2100, true).defaultPrevented).toBe(false)
    expect(wheel(2200, true).defaultPrevented).toBe(false)
    scroller.scrollTop = 650
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    expect(scroller.scrollTop).toBe(650)
  } finally {
    await act(async () => root.unmount())
    root = createRoot(host)
    geometry.mockRestore()
    request.mockRestore()
    cancelFrame.mockRestore()
    clock.mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

it("keeps a clicked tool header's top and still follows a later growth at the end", async () => {
  let notify: ResizeObserverCallback | null = null
  class LayoutObserver {
    constructor(callback: ResizeObserverCallback) {
      notify = callback
    }
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  const previous = globalThis.ResizeObserver
  Object.assign(globalThis, { ResizeObserver: LayoutObserver })
  let height = 500
  const geometry = vi
    .spyOn(HTMLElement.prototype, "scrollHeight", "get")
    .mockImplementation(function (this: HTMLElement) {
      return this.classList.contains("workspace-transcript") ? height : 0
    })
  const rect = vi
    .spyOn(HTMLElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLElement) {
      const slot = this.getAttribute("data-slot")
      const scroller = this.closest(".workspace-transcript")
      const offset = slot === "tool-trace-line" || slot === "tool-trace-step" ? 180 : 0
      const top = offset - (scroller instanceof HTMLElement ? scroller.scrollTop : 0)
      return {
        x: 0,
        y: top,
        top,
        left: 0,
        right: 0,
        bottom: top,
        width: 0,
        height: 0,
        toJSON() {
          return {}
        },
      } as DOMRect
    })
  const frames: FrameRequestCallback[] = []
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    frames.push(callback)
    return frames.length
  })
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
  const flush = async () => {
    const due = frames.splice(0)
    await act(async () => {
      for (const frame of due) frame(0)
    })
  }
  // The stack runs its pass in the frame after the observer delivers.
  const deliver = async () => {
    await act(async () =>
      (notify as ResizeObserverCallback | null)?.([], {} as ResizeObserver),
    )
    await flush()
  }
  try {
    await shown()
    const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
    const line = host.querySelector<HTMLElement>("[data-slot=tool-trace-line]")
    if (!scroller || !line) throw new Error("no tool header")
    Object.defineProperty(scroller, "clientHeight", { configurable: true, value: 400 })
    await deliver()
    scroller.scrollTop = 100
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    const top = () => line.getBoundingClientRect().top
    expect(top()).toBe(80)

    await act(async () => line.click())
    expect(scroller.hasAttribute("data-disclosure-hold")).toBe(true)
    height = 700
    await deliver()
    expect(scroller.scrollTop).toBe(100)
    expect(top()).toBe(80)

    const row = host.querySelector<HTMLElement>("[data-slot=tool-trace-step]")
    expect(row).not.toBeNull()
    const rowTop = () => row?.getBoundingClientRect().top
    expect(rowTop()).toBe(80)
    await act(async () => row?.click())
    height = 860
    await deliver()
    expect(scroller.scrollTop).toBe(100)
    expect(top()).toBe(80)
    expect(rowTop()).toBe(80)

    await flush()
    await flush()
    expect(scroller.hasAttribute("data-disclosure-hold")).toBe(false)
    height = 900
    await deliver()
    expect(scroller.scrollTop).toBe(100)
    expect(top()).toBe(80)

    scroller.scrollTop = 500
    await act(async () => scroller.dispatchEvent(new Event("scroll")))
    height = 1100
    await deliver()
    expect(scroller.scrollTop).toBe(700)
  } finally {
    await act(async () => root.unmount())
    root = createRoot(host)
    geometry.mockRestore()
    rect.mockRestore()
    vi.mocked(window.requestAnimationFrame).mockRestore()
    vi.mocked(window.cancelAnimationFrame).mockRestore()
    Object.assign(globalThis, { ResizeObserver: previous })
  }
})

describe("usage limit card", () => {
  it("shows the reset and the project preference, and hides a pure failure mark", async () => {
    const transcript = transcriptFrom(
      view("b", {
        usageLimitAutoContinue: true,
        messages: [
          {
            turn: 0,
            turnId: "m1",
            userText: "Hello",
            attachments: [],
            files: [],
            status: "failed",
            usageLimit: {
              provider: "claude",
              recovery: "timed_reset",
              resetsAtMs: Date.UTC(2026, 9, 21, 16, 0, 0),
              autoResuming: true,
            },
            parts: [],
          },
        ],
      }),
      1,
      () => 1,
      GATEWAY_NOW_MS,
    )
    await shown(fakeSource(), transcript)
    const card = host.querySelector("[data-usage-limit]")
    expect(card?.textContent).toContain("Usage limit reached")
    expect(card?.textContent).toContain(
      "Auto-continue this project's threads when limits reset",
    )
    expect(host.querySelector("[data-usage-limit-detail]")?.textContent).toMatch(
      /^Auto-resuming /,
    )
    expect(host.querySelector("[data-turn-terminal]")).toBeNull()
    expect(
      host.querySelector<HTMLInputElement>("[data-usage-limit] input")?.checked,
    ).toBe(true)
  })
})

describe("earlier turns loading and fallback row", () => {
  it("stops requesting when loadEarlier returns false and shows a Load Earlier control", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      let resolveFirst: (value: boolean) => void = () => {}
      const calls: number[][] = []
      source.loadEarlier = vi.fn((_sessionId: string, wanted: readonly number[]) => {
        calls.push([...wanted])
        if (calls.length === 1) {
          return new Promise<boolean>((resolve) => {
            resolveFirst = resolve
          })
        }
        return Promise.resolve(false)
      })
      const partialRunning: TranscriptValue = {
        ...emptyTranscript("b"),
        revision: 1,
        history: { omitted: false, unconfirmed: false, earlier: true },
        unread: { runs: [{ from: 0, to: 5 }], heads: [5] },
        activity: { label: "Working", since: 1000 },
        messages: [
          {
            id: "r5",
            role: "agent",
            at: 2,
            turn: 5,
            working: true,
            parts: [{ kind: "step", step: "run", label: "Run tool" }],
          },
        ],
      }
      await shown(source, partialRunning)
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      expect(host.querySelector('[data-earlier-turns="load"]')).not.toBeNull()
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      expect(calls).toEqual([[5]])
      const loadingRow = host.querySelector('[data-earlier-turns="loading"]')
      expect(loadingRow?.textContent).toContain("Loading earlier turns")
      await act(async () => {
        resolveFirst(false)
        await settle()
      })
      await flushFrames()
      await act(async () => {
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([[5]])
      const loadRow = host.querySelector('[data-earlier-turns="load"]')
      expect(loadRow).not.toBeNull()
      const button = loadRow?.querySelector("button")
      expect(button?.textContent).toBe("Load Earlier")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([[5]])
      await act(async () => {
        button?.click()
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([[5], [5]])
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
    }
  })

  it("shows the earlier-turns row in compact view even when the running turn draws only a progress row", async () => {
    window.localStorage.setItem("nessa.desktop.transcript-view", "compact")
    try {
      const source = fakeSource()
      const partialRunning: TranscriptValue = {
        ...emptyTranscript("b"),
        revision: 1,
        history: { omitted: false, unconfirmed: false, earlier: true },
        unread: { runs: [{ from: 0, to: 5 }], heads: [5] },
        activity: { label: "Working", since: 0 },
        messages: [
          {
            id: "r5",
            role: "agent",
            at: 2,
            turn: 5,
            working: true,
            parts: [{ kind: "step", step: "run", label: "Run tool" }],
          },
        ],
      }
      await shown(source, partialRunning)
      expect(
        host.querySelector(".workspace-transcript")?.getAttribute("data-transcript-view"),
      ).toBe("compact")
      expect(host.querySelectorAll(".workspace-message")).toHaveLength(0)
      expect(host.querySelector(".workspace-live")?.textContent).toContain("Working")
      expect(host.querySelector('[data-earlier-turns="load"] button')?.textContent).toBe(
        "Load Earlier",
      )
    } finally {
      window.localStorage.removeItem("nessa.desktop.transcript-view")
    }
  })

  it("ignores a late loadEarlier result after switching sessionId in place", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      let resolveA: (value: boolean) => void = () => {}
      const calls: [string, number[]][] = []
      source.loadEarlier = vi.fn((sessionId: string, wanted: readonly number[]) => {
        calls.push([sessionId, [...wanted]])
        if (sessionId === "a") {
          return new Promise<boolean>((resolve) => {
            resolveA = resolve
          })
        }
        return Promise.resolve(false)
      })
      const partial = (id: string): TranscriptValue => ({
        ...emptyTranscript(id),
        revision: 1,
        history: { omitted: false, unconfirmed: false, earlier: true },
        unread: { runs: [{ from: 0, to: 5 }], heads: [5] },
        messages: [
          {
            id: `r5-${id}`,
            role: "agent",
            at: 2,
            turn: 5,
            working: true,
            parts: [{ kind: "step", step: "run", label: "Run tool" }],
          },
        ],
      })
      source.transcripts.set("a", partial("a"))
      source.transcripts.set("b", partial("b"))
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      store.dispatch(openSession({ sessionId: "a" }))
      store.dispatch(openSession({ sessionId: "b" }))
      await settle()
      const scrollRef = createRef<HTMLDivElement>()
      const renderFor = async (sessionId: string) => {
        await act(async () => {
          root.render(
            <Provider store={store}>
              <ClockProvider now={() => 1000} elapsed={() => 1000}>
                <ClipboardProvider write={clipboardWrite}>
                  <LimitsContext.Provider value={noLimits}>
                    <Transcript
                      sessionId={sessionId}
                      scrollRef={scrollRef}
                      onHeadingVisible={() => {}}
                    />
                  </LimitsContext.Provider>
                </ClipboardProvider>
              </ClockProvider>
            </Provider>,
          )
        })
      }
      await renderFor("a")
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      expect(calls).toEqual([["a", [5]]])
      await renderFor("b")
      await act(async () => {
        resolveA(false)
        await settle()
      })
      await flushFrames()
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([
        ["a", [5]],
        ["b", [5]],
      ])
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
    }
  })

  it("retries stalled earlier-turn loading when the live edge transitions from running to settled on the same turn", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      let attempts = 0
      const makeTranscript = (
        working: boolean,
        revision: number,
        hasUnread = true,
      ): TranscriptValue => ({
        ...emptyTranscript("b"),
        revision,
        history: { omitted: false, unconfirmed: false, earlier: hasUnread },
        ...(hasUnread ? { unread: { runs: [{ from: 0, to: 4 }], heads: [5] } } : {}),
        messages: [
          {
            id: "r5-b",
            role: "agent",
            at: 2,
            turn: 5,
            ...(working ? { working: true as const } : {}),
            parts: [{ kind: "step", step: "run", label: "Run tool" }],
          },
        ],
      })
      source.loadEarlier = vi.fn(async () => {
        attempts += 1
        if (attempts >= 2) {
          const loaded = makeTranscript(false, 3, false)
          source.transcripts.set("b", loaded)
          source.emit({ kind: "transcript", transcript: loaded })
          return true
        }
        return false
      })
      const { store } = await shown(source, makeTranscript(true, 1))
      store.dispatch(followWorkspace())
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      await settle()
      expect(attempts).toBe(1)

      await act(async () => {
        const settled = makeTranscript(false, 2)
        source.transcripts.set("b", settled)
        source.emit({ kind: "transcript", transcript: settled })
        await settle()
      })
      await flushFrames()
      expect(attempts).toBe(2)
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
    }
  })

  it("does not carry near-top scroll state across session switches", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    let scrollHeight: ReturnType<typeof vi.spyOn> | undefined
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      const calls: string[] = []
      source.loadEarlier = vi.fn(async (sessionId: string) => {
        calls.push(sessionId)
        return false
      })
      const withUnread = (id: string, revision: number): TranscriptValue => ({
        ...emptyTranscript(id),
        revision,
        history: { omitted: false, unconfirmed: false, earlier: true },
        unread: { runs: [{ from: 0, to: 4 }], heads: [5] },
        messages: [
          {
            id: `r5-${id}`,
            role: "agent",
            at: 2,
            turn: 5,
            parts: [{ kind: "text", text: `Tail ${revision}` }],
          },
        ],
      })
      source.transcripts.set("a", withUnread("a", 1))
      source.transcripts.set("b", withUnread("b", 1))
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      store.dispatch(openSession({ sessionId: "a" }))
      store.dispatch(openSession({ sessionId: "b" }))
      await settle()
      store.dispatch(followWorkspace())
      const scrollRef = createRef<HTMLDivElement>()
      const renderFor = async (sessionId: string) => {
        await act(async () => {
          root.render(
            <Provider store={store}>
              <ClockProvider now={() => 1000} elapsed={() => 1000}>
                <ClipboardProvider write={clipboardWrite}>
                  <LimitsContext.Provider value={noLimits}>
                    <Transcript
                      sessionId={sessionId}
                      scrollRef={scrollRef}
                      onHeadingVisible={() => {}}
                    />
                  </LimitsContext.Provider>
                </ClipboardProvider>
              </ClockProvider>
            </Provider>,
          )
        })
      }
      await renderFor("a")
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual(["a"])

      scrollHeight = vi
        .spyOn(HTMLElement.prototype, "scrollHeight", "get")
        .mockReturnValue(2000)
      if (scroller) scroller.scrollTop = 1600
      await renderFor("b")
      await act(async () => {
        const updated = withUnread("b", 2)
        source.transcripts.set("b", updated)
        source.emit({ kind: "transcript", transcript: updated })
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual(["a"])
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
      scrollHeight?.mockRestore()
    }
  })

  it("stays stalled while tail text streams and resumes when startsAt shifts", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      let attempts = 0
      const makeTranscript = (
        revision: number,
        headStart: string,
        parts: TranscriptValue["messages"][number]["parts"],
        hasUnread = true,
      ): TranscriptValue => ({
        ...emptyTranscript("b"),
        revision,
        history: { omitted: false, unconfirmed: false, earlier: hasUnread },
        ...(hasUnread
          ? {
              unread: {
                runs: [{ from: 0, to: 4 }],
                heads: [5],
                headStarts: { 5: headStart },
              },
            }
          : {}),
        messages: [
          {
            id: "r5-b",
            role: "agent",
            at: 2,
            turn: 5,
            working: true,
            parts,
          },
        ],
      })
      source.loadEarlier = vi.fn(async () => {
        attempts += 1
        if (attempts >= 2) {
          const loaded = makeTranscript(
            5,
            "4:0",
            [{ kind: "text", text: "Loaded" }],
            false,
          )
          source.transcripts.set("b", loaded)
          source.emit({ kind: "transcript", transcript: loaded })
          return true
        }
        return false
      })
      const { store } = await shown(
        source,
        makeTranscript(1, "2:0", [{ kind: "text", text: "Chunk 1" }]),
      )
      store.dispatch(followWorkspace())
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      await settle()
      expect(attempts).toBe(1)

      await act(async () => {
        const streamed = makeTranscript(2, "2:0", [
          { kind: "text", text: "Chunk 1 and more streamed tail text" },
        ])
        source.transcripts.set("b", streamed)
        source.emit({ kind: "transcript", transcript: streamed })
        await settle()
      })
      await flushFrames()
      await act(async () => {
        const moreParts = makeTranscript(3, "2:0", [
          { kind: "text", text: "Chunk 1 and more streamed tail text" },
          { kind: "step", step: "run", label: "Another tool" },
        ])
        source.transcripts.set("b", moreParts)
        source.emit({ kind: "transcript", transcript: moreParts })
        await settle()
      })
      await flushFrames()
      expect(attempts).toBe(1)

      await act(async () => {
        const shifted = makeTranscript(4, "4:0", [
          { kind: "text", text: "Chunk 1 and more streamed tail text" },
          { kind: "step", step: "run", label: "Another tool" },
        ])
        source.transcripts.set("b", shifted)
        source.emit({ kind: "transcript", transcript: shifted })
        await settle()
      })
      await flushFrames()
      expect(attempts).toBe(2)
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
    }
  })

  it("auto-loads and chains earlier turns on short session b after in-place switch from session a", async () => {
    const frames: FrameRequestCallback[] = []
    const raf = vi
      .spyOn(window, "requestAnimationFrame")
      .mockImplementation((callback) => {
        frames.push(callback)
        return frames.length
      })
    const caf = vi.spyOn(window, "cancelAnimationFrame").mockImplementation(() => {})
    const clientHeight = vi
      .spyOn(HTMLElement.prototype, "clientHeight", "get")
      .mockReturnValue(400)
    const flushFrames = async () => {
      const due = frames.splice(0)
      await act(async () => {
        for (const frame of due) frame(0)
      })
    }
    try {
      const source = fakeSource()
      const calls: [string, number[]][] = []
      const makeTranscript = (
        id: string,
        revision: number,
        unread?: TranscriptValue["unread"],
      ): TranscriptValue => ({
        ...emptyTranscript(id),
        revision,
        history: { omitted: false, unconfirmed: false, earlier: unread !== undefined },
        ...(unread ? { unread } : {}),
        messages: [
          {
            id: `tail-${id}`,
            role: "agent",
            at: 2,
            turn: 5,
            parts: [{ kind: "text", text: `Tail ${id}` }],
          },
        ],
      })
      source.loadEarlier = vi.fn(async (sessionId: string, wanted: readonly number[]) => {
        calls.push([sessionId, [...wanted]])
        if (sessionId === "b" && wanted.includes(5)) {
          const next = makeTranscript("b", 2, { runs: [{ from: 0, to: 5 }], heads: [] })
          source.transcripts.set("b", next)
          source.emit({ kind: "transcript", transcript: next })
          return true
        }
        if (sessionId === "b" && wanted.includes(4)) {
          const done = makeTranscript("b", 3, undefined)
          source.transcripts.set("b", done)
          source.emit({ kind: "transcript", transcript: done })
          return true
        }
        return false
      })
      source.transcripts.set(
        "a",
        makeTranscript("a", 1, { runs: [{ from: 0, to: 4 }], heads: [] }),
      )
      source.transcripts.set(
        "b",
        makeTranscript("b", 1, {
          runs: [{ from: 0, to: 5 }],
          heads: [5],
          headStarts: { 5: "1:0" },
        }),
      )
      const store = testStore(source)
      await store.dispatch(loadWorkspace())
      store.dispatch(openSession({ sessionId: "a" }))
      store.dispatch(openSession({ sessionId: "b" }))
      await settle()
      store.dispatch(followWorkspace())
      const scrollRef = createRef<HTMLDivElement>()
      const renderFor = async (sessionId: string) => {
        await act(async () => {
          root.render(
            <Provider store={store}>
              <ClockProvider now={() => 1000} elapsed={() => 1000}>
                <ClipboardProvider write={clipboardWrite}>
                  <LimitsContext.Provider value={noLimits}>
                    <Transcript
                      sessionId={sessionId}
                      scrollRef={scrollRef}
                      onHeadingVisible={() => {}}
                    />
                  </LimitsContext.Provider>
                </ClipboardProvider>
              </ClockProvider>
            </Provider>,
          )
        })
      }
      await renderFor("a")
      const scroller = host.querySelector<HTMLElement>(".workspace-transcript")
      await act(async () => {
        scroller?.dispatchEvent(new Event("scroll"))
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([["a", [3]]])

      await renderFor("b")
      await act(async () => {
        await settle()
      })
      await flushFrames()
      await act(async () => {
        await settle()
      })
      await flushFrames()
      expect(calls).toEqual([
        ["a", [3]],
        ["b", [5]],
        ["b", [4]],
      ])
    } finally {
      raf.mockRestore()
      caf.mockRestore()
      clientHeight.mockRestore()
    }
  })
})
