import { describe, expect, it } from "vitest"
import type { DeckEvent } from "../../../conversation/ask"
import {
  chatAskAfter,
  chatAsks,
  deckOf,
  firstPlace,
  pagePick,
  type ChatAnswer,
  type ChatAsk,
  type Place,
} from "./chat-ask"
import {
  openViewer,
  questionAnswer,
  viewerReducer,
  type ViewerState,
} from "./decisions-viewer"
import type { TranscriptAsked } from "./transcript"
import { questionPages, pageId, type WaitingDecision } from "./waiting-decisions"

const field = (key: string, more: Partial<TranscriptAsked> = {}): TranscriptAsked => ({
  key,
  prompt: `${key}?`,
  multiSelect: false,
  freeText: true,
  required: false,
  options: [
    { value: "x", label: "Ex" },
    { value: "y", label: "Why" },
  ],
  ...more,
})

const asker = {
  sessionId: "s",
  title: "Chat",
  channelId: "c",
  agent: "Agent",
  askedAtMs: 1,
  blocking: true,
}

const pages = (...fields: TranscriptAsked[]): readonly WaitingDecision[] =>
  questionPages({
    executionId: "e",
    questionId: "q",
    message: "All of it",
    questions: fields,
  }).map((page) => ({
    ...asker,
    item: page.key,
    page,
    ask: {
      askId: pageId(page),
      question: page.field.prompt,
      choices: page.field.options.map(({ label }) => ({ label, consequence: "" })),
      recommended: -1,
      reason: "",
    },
  }))

const owner: readonly WaitingDecision[] = [
  {
    ...asker,
    item: "ask",
    ask: {
      askId: "ask",
      question: "Ship it?",
      choices: [
        { label: "Ship", consequence: "It goes out." },
        { label: "Use a folder", consequence: "You pick it.", picks: "folder" },
      ],
      recommended: 0,
      reason: "Tests pass.",
    },
  },
]

function start(listed: readonly WaitingDecision[]) {
  const state = openViewer(listed, undefined)
  const ask = chatAsks(state, listed, "s")[0]
  if (!ask) throw new Error("nothing asked")
  return { state, ask, place: firstPlace(state, ask) }
}

interface Walk {
  readonly state: ViewerState
  readonly place: Place
  readonly answer?: ChatAnswer
  readonly displaced?: string
}

function walk(
  listed: readonly WaitingDecision[],
  ask: ChatAsk,
  from: Walk,
  ...events: DeckEvent[]
): Walk {
  return events.reduce<Walk>((now, event) => {
    const {
      events: changes,
      at,
      step,
      answer,
      displaced,
    } = chatAskAfter(now.state, listed, ask, now.place, event)
    return {
      state: changes.reduce(viewerReducer, now.state),
      place: { at, step },
      ...(answer ? { answer } : {}),
      ...(displaced === undefined ? {} : { displaced }),
    }
  }, from)
}

describe("a decision on the message box", () => {
  it("[WINASK-002|test|one-press-answers] sends the option with its place", () => {
    const { ask, ...from } = start(owner)
    expect(walk(owner, ask, from, { kind: "pick", value: "Ship" }).answer).toEqual({
      kind: "message",
      text: "Ship",
      choice: 0,
    })
  })

  it("[WINASK-003|test|own-words] sends own words without an option", () => {
    const { ask, ...from } = start(owner)
    expect(walk(owner, ask, from, { kind: "words", words: " Wait " }).answer).toEqual({
      kind: "message",
      text: "Wait",
    })
  })

  it("[WINASK-006|test|folder-first] asks for the folder before it sends", () => {
    const { ask, ...from } = start(owner)
    expect(
      walk(owner, ask, from, { kind: "pick", value: "Use a folder" }).answer,
    ).toEqual({ kind: "folder", choice: 1 })
  })

  it("[WINASK-004|test|half-written-rethink] leaves a half-written Rethink out", () => {
    const { ask, state, place } = start(owner)
    const rethinking = viewerReducer(state, {
      type: "draft",
      askId: "ask",
      draft: { own: "wrong", rethink: true },
    })
    expect(deckOf(rethinking, ask, place).given.size).toBe(0)
  })
})

describe("an agent's own questions on the message box", () => {
  it("[WINASK-002|test|answered-whole] locks every card and sends them together", () => {
    const listed = pages(field("a"), field("b"))
    const { ask, ...from } = start(listed)
    const first = walk(listed, ask, from, { kind: "pick", value: "y" })
    expect(first.place.at).toBe(1)
    expect(Object.keys(first.state.locks)).toEqual([listed[0]?.ask.askId])
    const sent = walk(
      listed,
      ask,
      first,
      { kind: "words", words: "both" },
      { kind: "enter" },
    )
    expect(sent.answer).toEqual({ kind: "choices" })
    expect(questionAnswer(sent.state, listed, ask.item)).toEqual([
      { key: "a", values: ["y"] },
      { key: "b", values: [], ownWords: "both" },
    ])
  })

  it("[WINASK-004|test|picked-in-decisions] goes on where the Decisions view stopped", () => {
    const listed = pages(field("a"), field("b"))
    const { ask, state } = start(listed)
    const askId = listed[0]?.ask.askId ?? ""
    const there = [
      { type: "draft", askId, draft: { choice: 1 } } as const,
      { type: "lock", askId, listed } as const,
    ].reduce(viewerReducer, state)
    const place = firstPlace(there, ask)
    expect(place.at).toBe(1)
    expect(deckOf(there, ask, place).given.get("a")).toEqual({ values: ["y"] })
  })

  it("[WINASK-002|test|changed-before-sending] changes a card that was already given", () => {
    const listed = pages(field("a"), field("b"))
    const { ask, ...from } = start(listed)
    const sent = walk(
      listed,
      ask,
      from,
      { kind: "pick", value: "y" },
      { kind: "pick", value: "x" },
      { kind: "move", by: -1 },
      { kind: "pick", value: "x" },
      { kind: "enter" },
    )
    expect(sent.answer).toEqual({ kind: "choices" })
    expect(questionAnswer(sent.state, listed, ask.item)).toEqual([
      { key: "a", values: ["x"] },
      { key: "b", values: ["x"] },
    ])
  })

  it("[WINASK-003|test|words-beside-picks] keeps words written beside picks", () => {
    const listed = pages(field("a", { multiSelect: true }))
    const { ask, ...from } = start(listed)
    const sent = walk(
      listed,
      ask,
      from,
      { kind: "pick", value: "y" },
      { kind: "words", words: "and more" },
    )
    expect(sent.answer).toEqual({ kind: "choices" })
    expect(questionAnswer(sent.state, listed, ask.item)).toEqual([
      { key: "a", values: ["y"], ownWords: "and more" },
    ])
  })

  it("[WINASK-003|test|words-back] hands back words a pick replaced", () => {
    const listed = pages(field("a"), field("b"))
    const { ask, ...from } = start(listed)
    const turned = walk(
      listed,
      ask,
      from,
      { kind: "words", words: "mine" },
      { kind: "move", by: -1 },
      { kind: "pick", value: "x" },
    )
    expect(turned.displaced).toBe("mine")
  })

  it("[WINASK-002|test|skipped] skips a question, and declines a required set", () => {
    const one = pages(field("a"))
    const single = start(one)
    expect(walk(one, single.ask, single, { kind: "skip" }).answer).toEqual({
      kind: "declined",
    })
    const needed = pages(field("a", { required: true }), field("b"))
    const set = start(needed)
    expect(walk(needed, set.ask, set, { kind: "skip" }).answer).toEqual({
      kind: "declined",
    })
  })

  it("[WINASK-002|test|every-order] every order of presses sends what the cards show", () => {
    const steps: readonly DeckEvent[] = [
      { kind: "pick", value: "x" },
      { kind: "pick", value: "y" },
      { kind: "words", words: "w" },
      { kind: "skip" },
      { kind: "wordsBack" },
      { kind: "move", by: -1 },
      { kind: "move", by: 1 },
      { kind: "enter" },
    ]
    const shapes = [
      pages(field("a"), field("b", { required: true })),
      pages(field("a", { multiSelect: true }), field("b")),
      pages(
        field("a", { multiSelect: true, required: true }),
        field("b", { freeText: false }),
      ),
    ]
    for (const listed of shapes) {
      const { ask, ...from } = start(listed)
      const seen = new Set<string>()
      let open: Walk[] = [from]
      while (open.length > 0) {
        const next: Walk[] = []
        for (const now of open)
          for (const step of steps) {
            const after = walk(listed, ask, now, step)
            if (after.answer?.kind === "choices") {
              const shown = [...deckOf(after.state, ask, after.place).given]
                .filter(([, given]) => given !== null)
                .map(([key, given]) => ({ key, ...given }))
              const sent = questionAnswer(after.state, listed, ask.item)
              expect([...sent].sort((a, b) => a.key.localeCompare(b.key))).toEqual(
                shown.sort((a, b) => a.key.localeCompare(b.key)),
              )
              expect(
                Object.keys(
                  viewerReducer(after.state, {
                    type: "send",
                    sessionId: "s",
                    item: ask.item,
                    listed,
                  }).flights,
                ),
              ).toEqual(["s"])
            }
            const key = JSON.stringify([
              after.state.drafts,
              after.state.locks,
              after.place,
            ])
            if (after.answer || seen.has(key)) continue
            seen.add(key)
            next.push(after)
          }
        open = next
      }
      expect(seen.size).toBeGreaterThan(10)
    }
  })
})

describe("a pick in the Decisions view", () => {
  const page = (more: Partial<TranscriptAsked> = {}) => {
    const [first] = questionPages({
      executionId: "e",
      questionId: "q",
      message: "All of it",
      questions: [field("a", more)],
    })
    if (!first) throw new Error("no page")
    return first
  }

  it("[WINASK-004|test|words-stay-beside-picks] keeps the words beside it where the question takes both", () => {
    const many = page({ multiSelect: true })
    expect(pagePick(many, { picks: [1], note: "w" }, 0)).toEqual({
      draft: { picks: [0, 1], note: "w" },
    })
    expect(pagePick(many, { picks: [1], note: "w" }, 1)).toEqual({ draft: { own: "w" } })
    expect(pagePick(many, { picks: [1] }, 1)).toEqual({ draft: { picks: [] } })
    expect(pagePick(page({ required: true }), { own: "w" }, 0)).toEqual({
      draft: { choice: 0, note: "w" },
    })
  })

  it("[WINASK-003|test|words-back] hands back the words it replaced", () => {
    expect(pagePick(page(), { own: "w" }, 0)).toEqual({
      draft: { choice: 0 },
      displaced: "w",
    })
  })
})
