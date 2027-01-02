// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

import { textContent } from "../model"
import { SETTLE_MS } from "../model/panel-asks"
import type { AskedField, AskedQuestion } from "../model/question-deck"
import type { QuestionAsks } from "./use-question-asks"

const dispatch = vi.fn()
vi.mock("../adapters/store/hooks", () => ({ useConversationDispatch: () => dispatch }))
vi.mock("../adapters/store/slice", () => ({
  controlConversation: Object.assign(
    (request: unknown) => ({ type: "control", request }),
    { rejected: { match: (finished: unknown) => finished === "rejected" } },
  ),
  refollowConversation: (id: string) => ({ type: "refollow", id }),
  wordsKept: (kept: unknown) => ({ type: "words", kept }),
}))

const { AskCard } = await import("./ask-card")
const { useQuestionAsks } = await import("./use-question-asks")

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const FIRST = "00000000-0000-4000-8000-000000000001"
const SECOND = "00000000-0000-4000-8000-000000000002"

const field = (key: string, more: Partial<AskedField> = {}): AskedField => ({
  key,
  prompt: `Asked under ${key}`,
  multiSelect: false,
  freeText: true,
  required: false,
  options: [
    { value: "a", label: "Apple" },
    { value: "b", label: "Banana" },
  ],
  ...more,
})
const ask = (questions: AskedField[], questionSetId = "0".repeat(32)): AskedQuestion => ({
  questionSetId,
  turnId: "run",
  questionId: "1",
  message: "Which?",
  questions,
})
type Chat = Parameters<typeof useQuestionAsks>[0]
const chat = (questions: AskedQuestion[], more: Partial<Chat> = {}): Chat => ({
  id: "conversation",
  serverConversationId: FIRST,
  controlPending: false,
  remote: { questions, questionsWaiting: [] },
  ...more,
})

let host: HTMLDivElement
let root: Root
let asks: QuestionAsks
const ended = vi.fn()

function Asked({
  conversation,
  drawn,
  online,
}: {
  conversation: Chat
  drawn: boolean
  online: boolean
}) {
  asks = useQuestionAsks(conversation, { gatewayAvailable: online, drawn })
  return <AskCard asks={asks} gatewayAvailable={online} onEnd={ended} />
}
const show = (conversation: Chat, { drawn = true, online = true } = {}) =>
  act(async () =>
    root.render(<Asked conversation={conversation} drawn={drawn} online={online} />),
  )
const settle = () => act(async () => vi.advanceTimersByTimeAsync(SETTLE_MS))
const button = (label: string) =>
  [...host.querySelectorAll("button")].find(
    (each) =>
      (each.querySelector("b") ?? each).textContent === label ||
      each.getAttribute("aria-label") === label,
  )
const found = (label: string) => {
  const drawn = button(label)
  if (!drawn) throw new Error(`No button says ${label}`)
  return drawn
}
const press = (label: string, detail = 1) =>
  act(async () => {
    found(label).dispatchEvent(new MouseEvent("click", { bubbles: true, detail }))
  })
const key = async (label: string, init: KeyboardEventInit) => {
  const event = new KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init })
  await act(async () => {
    found(label).dispatchEvent(event)
  })
  return event
}
const say = async (words: string) => {
  let said: ReturnType<QuestionAsks["say"]> | undefined
  await act(async () => {
    said = asks.say(words ? textContent(words) : [], () => dispatch({ type: "clear" }))
  })
  return said
}
const title = () => host.querySelector(".question-dock-title")?.textContent
const sent = () =>
  dispatch.mock.calls.flatMap(([action]) =>
    action.type === "control" ? [action.request.control.choices] : [],
  )
const wordsBack = () =>
  dispatch.mock.calls.flatMap(([action]) =>
    action.type === "words" ? [action.kept.words] : [],
  )

beforeEach(() => {
  dispatch.mockReset()
  ended.mockClear()
  vi.useFakeTimers()
  vi.stubGlobal("matchMedia", () => ({ matches: true }))
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

it("[PANELASK-011|test|question-press-too-soon] a press, Enter or words that land as the card appears answer nothing", async () => {
  await show(chat([ask([field("x")])]))
  await press("Apple")
  expect(await say("mine")).toBe("held")
  expect(await say("")).toBe("held")
  expect(sent()).toEqual([])
  await settle()
  await press("Apple")
  expect(sent()).toEqual([[{ key: "x", values: ["a"] }]])
})

it("[PANELASK-011|test|question-offline] nothing is answered while the gateway is away, and words stay in the box", async () => {
  await show(chat([ask([field("x")])]), { online: false })
  await settle()
  await press("Apple")
  expect(await say("mine")).toBe("held")
  expect(sent()).toEqual([])
})

it("[PANELASK-011|test|one-card-at-a-time] several questions show one card, and the pager moves between them", async () => {
  await show(chat([ask([field("x"), field("y"), field("z")])]))
  await settle()
  expect([title(), host.querySelectorAll(".ask-deck-behind").length]).toEqual([
    "Asked under x",
    2,
  ])
  await press("Next question")
  await press("Next question")
  expect([title(), host.querySelectorAll(".ask-deck-behind").length]).toEqual([
    "Asked under z",
    0,
  ])
  await press("Previous question")
  expect(title()).toBe("Asked under y")
})

it("[PANELASK-012|test|press-then-enter] after presses with the pointer, Enter in the message box goes on and sends", async () => {
  await show(chat([ask([field("x", { multiSelect: true }), field("y")])]))
  await settle()
  await press("Banana")
  expect(ended).toHaveBeenCalled()
  await say("")
  expect(title()).toBe("Asked under y")
  await settle()
  await press("Apple")
  expect(sent()).toEqual([])
  await say("")
  expect(sent()).toEqual([
    [
      { key: "x", values: ["b"] },
      { key: "y", values: ["a"] },
    ],
  ])
})

it("[PANELASK-012|test|enter-on-an-option] Enter on an option picks it and goes on, and a held key does nothing", async () => {
  await show(chat([ask([field("x", { multiSelect: true })])]))
  await settle()
  expect((await key("Apple", { key: "Enter", repeat: true })).defaultPrevented).toBe(true)
  expect((await key("Apple", { key: " ", repeat: true })).defaultPrevented).toBe(true)
  expect(sent()).toEqual([])
  await key("Apple", { key: "Enter" })
  expect(sent()).toEqual([[{ key: "x", values: ["a"] }]])
})

it("[PANELASK-017|test|letter-pressed-on-the-card] a letter pressed on an option picks the option it names, once, and never with a shortcut", async () => {
  await show(chat([ask([field("x", { multiSelect: true })])]))
  await settle()
  const pressed = () => found("Banana").getAttribute("aria-pressed")
  await key("Apple", { key: "b", metaKey: true })
  expect(pressed()).toBe("false")
  expect((await key("Apple", { key: "b" })).defaultPrevented).toBe(true)
  expect(pressed()).toBe("true")
  await key("Apple", { key: "b", repeat: true })
  expect(pressed()).toBe("true")
  expect((await key("Apple", { key: "c" })).defaultPrevented).toBe(false)
})

it("[PANELASK-017|test|letter-typed-in-the-box] a letter sent alone picks its option, even where own words are not taken, and other words stay words", async () => {
  await show(chat([ask([field("x", { freeText: false })])]))
  expect(await say("b")).toBe("held")
  await settle()
  expect(await say("b")).toBe("taken")
  await show(chat([ask([field("x")], "1".repeat(32))]))
  await settle()
  expect(await say("c")).toBe("taken")
  expect(sent()).toEqual([
    [{ key: "x", values: ["b"] }],
    [{ key: "x", values: [], ownWords: "c" }],
  ])
})

it("[PANELASK-017|test|letter-keeps-earlier-words] the box is emptied before the words a letter takes the place of go back to it", async () => {
  await show(chat([ask([field("x"), field("y")])]))
  await settle()
  await say("my long words")
  await press("Previous question")
  await settle()
  dispatch.mockClear()
  expect(asks.named(textContent(" B "))).toBe("b")
  expect(asks.named(textContent("both"))).toBeUndefined()
  expect(await say("b")).toBe("taken")
  expect(dispatch.mock.calls.map(([action]) => action.type)).toEqual(["clear", "words"])
  expect(wordsBack()).toEqual(["my long words"])
})

it("[PANELASK-017|test|a-decision-has-no-skip] a card that cannot be skipped offers no Skip, and marks the option a typed letter names", async () => {
  await show(chat([ask([field("x")])]))
  expect(button("Skip")).toBeDefined()
  await act(async () =>
    root.render(
      <AskCard
        asks={{ ...asks, skips: false }}
        named="b"
        gatewayAvailable
        onEnd={ended}
      />,
    ),
  )
  expect(button("Skip")).toBeUndefined()
  expect(found("Banana").hasAttribute("data-named")).toBe(true)
  expect(found("Apple").hasAttribute("data-named")).toBe(false)
})

it("[PANELASK-012|test|focus-follows] a keyboard press keeps its place until its card leaves", async () => {
  await show(chat([ask([field("x", { multiSelect: true }), field("y")])]))
  await settle()
  found("Apple").focus()
  await press("Apple", 0)
  expect(ended).not.toHaveBeenCalled()
  await key("Apple", { key: "Enter" })
  expect(ended).toHaveBeenCalled()
})

it("[PANELASK-013|test|typed-answer] typed words answer the card, and files or a question without own words send a message", async () => {
  await show(chat([ask([field("x")])]))
  await settle()
  expect(await say("mine")).toBe("taken")
  expect(sent()).toEqual([[{ key: "x", values: [], ownWords: "mine" }]])
  await show(chat([ask([field("x", { freeText: false })], "1".repeat(32))]))
  await settle()
  expect(await say("mine")).toBe("message")
  await show(chat([]))
  expect(await say("mine")).toBe("message")
})

it("[PANELASK-013|test|refused-answer-keeps] an answer that was refused stays on the card, and its words can go back to the box", async () => {
  dispatch.mockImplementation(({ type }) => (type === "control" ? "rejected" : undefined))
  await show(chat([ask([field("x")])]))
  await settle()
  await say("mine")
  expect(host.textContent).toContain("You wrote: mine")
  await press("Send")
  expect(sent()).toHaveLength(2)
  await press("Edit")
  expect(wordsBack()).toEqual(["mine"])
  expect(host.textContent).not.toContain("You wrote")
})

it("[PANELASK-013|test|question-gone-words-back] words on a card whose question ended elsewhere go back to the box", async () => {
  await show(chat([ask([field("x"), field("y")])]))
  await settle()
  await say("mine")
  await show(
    chat([], {
      remote: {
        questions: [],
        questionsWaiting: [
          { questionSetId: "0".repeat(32), message: "Which?", failed: false },
        ],
      },
    }),
  )
  expect(wordsBack()).toEqual([])
  await show(chat([]))
  expect(wordsBack()).toEqual(["mine"])
})

it("[PANELASK-013|test|sent-words-stay-sent] words that were sent do not come back when the question leaves", async () => {
  await show(chat([ask([field("x")])]))
  await settle()
  await say("mine")
  await show(chat([]))
  expect(wordsBack()).toEqual([])
})

it("[PANELASK-011|test|another-chat] picks stay with their own chat", async () => {
  const several = [ask([field("x"), field("y")])]
  await show(chat(several))
  await settle()
  await press("Apple")
  await show(chat(several, { id: "other", serverConversationId: SECOND }))
  expect(title()).toBe("Asked under x")
  await show(chat(several))
  expect(title()).toBe("Asked under y")
})

it("[PANELASK-011|test|question-loading] says when it is loading, and offers Try again when it could not load", async () => {
  const waiting = (failed: boolean) =>
    chat([], {
      remote: {
        questions: [],
        questionsWaiting: [{ questionSetId: "q", message: "Which?", failed }],
      },
    })
  await show(waiting(false))
  expect(title()).toBe("Loading this question")
  expect(host.querySelectorAll("button")).toHaveLength(0)
  await show(waiting(true))
  await press("Try again")
  expect(dispatch).toHaveBeenCalledWith({ type: "refollow", id: "conversation" })
})

it("[PANELASK-012|test|skip-a-required-set] a required question among several says it skips them all", async () => {
  await show(chat([ask([field("x", { required: true }), field("y")])]))
  await settle()
  await press("Skip all")
  expect(sent()).toEqual([null])
})

it("[PANELASK-011|test|double-press] the second press of a double-click does nothing to the card that came up", async () => {
  await show(chat([ask([field("x"), field("y", { required: true })])]))
  await settle()
  await press("Skip")
  await press("Skip all", 2)
  await press("Apple", 2)
  expect([title(), sent()]).toEqual(["Asked under y", []])
  await settle()
  await press("Apple")
  await say("")
  expect(sent()).toEqual([[{ key: "y", values: ["a"] }]])
})

it("[PANELASK-013|test|declined-words-back] declining them all gives the typed words back once it is taken", async () => {
  await show(chat([ask([field("x"), field("y", { required: true })])]))
  await settle()
  await say("mine")
  await settle()
  await press("Skip all")
  expect([sent(), wordsBack()]).toEqual([[null], ["mine"]])
})

it("[PANELASK-013|test|answered-in-two-chats] words sent in one chat stay sent while another chat is answered", async () => {
  await show(chat([ask([field("x")])]))
  await settle()
  await say("mine")
  const other = { id: "other", serverConversationId: SECOND }
  await show(chat([ask([field("x")])], other))
  await settle()
  await say("theirs")
  await show(chat([]))
  await show(chat([], other))
  expect([sent().length, wordsBack()]).toEqual([2, []])
})

it("[PANELASK-012|test|answered-once] a question that was answered takes nothing more while it is still listed", async () => {
  await show(chat([ask([field("x")])]))
  await settle()
  await press("Apple")
  await settle()
  await press("Banana")
  expect(await say("mine")).toBe("held")
  expect(sent()).toHaveLength(1)
})
