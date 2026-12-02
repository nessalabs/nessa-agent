import { describe, expect, it } from "vitest"
import { questionChoicesReady } from "../../../conversation"
import {
  canDecline,
  canLock,
  canSend,
  inFront,
  locked,
  openViewer,
  questionAnswer,
  viewerReducer,
  whole,
  type ViewerEvent,
  type ViewerState,
} from "./decisions-viewer"
import type { TranscriptQuestion } from "./transcript"
import { waitingDecisions, type WaitingDecision } from "./waiting-decisions"
import type { SessionSummary } from "./workspace-index"

function question(
  key: string,
  fields = ["scope", "when"],
  required: readonly string[] = [],
): TranscriptQuestion {
  return {
    key,
    executionId: "e1",
    questionId: `q-${key}`,
    message: "Two things before I publish",
    questions: fields.map((field) => ({
      key: field,
      prompt: `Which ${field}?`,
      multiSelect: false,
      freeText: true,
      required: required.includes(field),
      options: [
        { value: `${field}-a`, label: `${field} A` },
        { value: `${field}-b`, label: `${field} B` },
      ],
    })),
  }
}

function session(id: string, questions: readonly TranscriptQuestion[]): SessionSummary {
  return {
    id,
    channelId: "ch",
    title: `Chat ${id}`,
    model: { provider: "claude", modelId: "sonnet" },
    status: "needs-you",
    startedAt: 0,
    updatedAt: 0,
    preview: "",
    pinned: false,
    unread: false,
    ...(questions.length ? { questions } : {}),
    revision: 1,
  }
}

function listOf(asked: string | undefined): readonly WaitingDecision[] {
  return waitingDecisions([session("c1", asked ? [question(asked)] : [])])
}

function mulberry32(seed: number) {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/**
 * The world of QuestionPages.tla, played at random against the reducer: the
 * gateway's question (`waiting`), the window's lagging list, and outcomes that
 * may or may not have arrived. Each answer that goes is checked whole, and no
 * question is answered twice.
 */
function run(seed: number, steps: number) {
  const random = mulberry32(seed)
  const pick = <T>(items: readonly T[]) => items[Math.floor(random() * items.length)] as T
  let next = 1
  let waiting: string | undefined
  let listed = listOf(undefined)
  let viewer: ViewerState = openViewer(listed, undefined)
  const got = new Map<string, number>()
  let flight: { item: string; answer: readonly unknown[] } | undefined
  const apply = (event: ViewerEvent) => {
    viewer = viewerReducer(viewer, event)
  }
  for (let step = 0; step < steps; step += 1) {
    const where = `seed ${seed} step ${step}`
    const roll = random()
    if (roll < 0.08 && next <= 5) {
      waiting = `k${next}`
      next += 1
    } else if (roll < 0.12) {
      waiting = undefined
    } else if (roll < 0.25) {
      listed = listOf(waiting)
      apply({ type: "listed", listed })
    } else if (roll < 0.35) {
      const { shown } = inFront(viewer, listed)
      if (shown.length) apply({ type: "go", askId: pick(shown).ask.askId, listed })
    } else if (roll < 0.5) {
      const { shown, index } = inFront(viewer, listed)
      const front = shown[index]
      if (front) {
        // Every field here is optional, so a page may be left unanswered, and
        // a pick made on a page that is already decided must not undo it.
        const kept = viewer.locks[front.ask.askId]
        const draw = random()
        if (draw < 0.8)
          apply({
            type: "draft",
            askId: front.ask.askId,
            draft: draw < 0.65 ? { choice: Math.floor(random() * 2) } : { own: "x" },
          })
        apply({ type: "lock", askId: front.ask.askId, listed })
        if (kept && viewer.locks[front.ask.askId] !== kept)
          throw new Error(`a decided page changed without Change at ${where}`)
      }
    } else if (roll < 0.58) {
      const { shown } = inFront(viewer, listed)
      if (shown.length) apply({ type: "unlock", askId: pick(shown).ask.askId, listed })
    } else if (roll < 0.62) {
      const item = listed[0]?.item
      if (item !== undefined) {
        const before = viewer
        apply({ type: "send", sessionId: "c1", item, listed, skip: true })
        if (viewer !== before) {
          if (flight) throw new Error(`OneFlightPerChat broke at ${where}`)
          flight = { item, answer: [] }
        }
      }
    } else if (roll < 0.78) {
      const item = listed[0]?.item
      if (item !== undefined) {
        const before = viewer
        const answer = questionAnswer(viewer, listed, item)
        apply({ type: "send", sessionId: "c1", item, listed })
        if (viewer !== before) {
          if (flight) throw new Error(`OneFlightPerChat broke at ${where}`)
          const said = Object.values(before.locks).filter(
            (each) => each.item === item && !("none" in each.draft),
          ).length
          if (!whole(before, listed, item) || answer.length !== said)
            throw new Error(`WholeAnswer broke at ${where}`)
          const fields = listed.flatMap((each) =>
            each.item === item && each.page ? [each.page.field] : [],
          )
          if (!questionChoicesReady(fields, answer))
            throw new Error(`an answer the question does not take went at ${where}`)
          flight = { item, answer }
        }
      }
    } else if (flight) {
      const r = random()
      const outcome = r < 0.5 ? "sent" : r < 0.75 ? "unknown" : "failed"
      const landed = outcome === "sent" || (outcome === "unknown" && random() < 0.5)
      if (landed) {
        got.set(flight.item, (got.get(flight.item) ?? 0) + 1)
        if ((got.get(flight.item) ?? 0) > 1)
          throw new Error(`AnsweredOnce broke for ${flight.item} at ${where}`)
        if (waiting === flight.item) waiting = undefined
      }
      // While it goes, what it carries never changes.
      const still = questionAnswer(viewer, listed, flight.item)
      if (
        flight.answer.length &&
        still.length &&
        JSON.stringify(still) !== JSON.stringify(flight.answer)
      )
        throw new Error(`WholeAnswer broke (changed while going) at ${where}`)
      apply({ type: "settled", sessionId: "c1", item: flight.item, outcome, listed })
      flight = undefined
    }
  }
}

describe("Question pages (QuestionPages.tla)", () => {
  it("keeps the model's rules over random runs", () => {
    for (let seed = 1; seed <= 400; seed += 1) run(seed, 150)
  })

  it("lists one page per thing a question asks, once it is read", () => {
    const loading: TranscriptQuestion = { ...question("k1"), loading: "reading" }
    expect(waitingDecisions([session("c1", [loading])])).toEqual([])
    const pages = listOf("k1")
    expect(pages.map((each) => [each.item, each.page?.at, each.ask.question])).toEqual([
      ["k1", 0, "Which scope?"],
      ["k1", 1, "Which when?"],
    ])
  })

  it("sends one answer only once every page is decided, then moves on", () => {
    const listed = listOf("k1")
    const [first, second] = listed as [WaitingDecision, WaitingDecision]
    let state = openViewer(listed, { sessionId: "c1" })
    state = viewerReducer(state, {
      type: "draft",
      askId: first.ask.askId,
      draft: { choice: 1 },
    })
    state = viewerReducer(state, { type: "lock", askId: first.ask.askId, listed })
    expect(locked(state, first)).toBe(true)
    expect(inFront(state, listed).index).toBe(1)
    expect(canSend(state, listed, "c1", "k1")).toBe(false)
    state = viewerReducer(state, {
      type: "draft",
      askId: second.ask.askId,
      draft: { own: "Friday" },
    })
    state = viewerReducer(state, { type: "lock", askId: second.ask.askId, listed })
    expect(canSend(state, listed, "c1", "k1")).toBe(true)
    expect(questionAnswer(state, listed, "k1")).toEqual([
      { key: "scope", values: ["scope-b"] },
      { key: "when", values: [], ownWords: "Friday" },
    ])
    state = viewerReducer(state, { type: "send", sessionId: "c1", item: "k1", listed })
    state = viewerReducer(state, { type: "unlock", askId: first.ask.askId, listed })
    expect(locked(state, first)).toBe(true)
    state = viewerReducer(state, {
      type: "settled",
      sessionId: "c1",
      item: "k1",
      outcome: "sent",
      listed,
    })
    expect(inFront(state, listed).shown).toEqual([])
    expect(state.answered.at(-1)?.rows).toEqual([
      { question: "Which scope?", answer: "scope B" },
      { question: "Which when?", answer: "Friday" },
    ])
  })

  it("lets go of a replaced question's decided pages, never the new one's", () => {
    const old = listOf("k1")
    let state = openViewer(old, undefined)
    state = viewerReducer(state, {
      type: "draft",
      askId: old[0]!.ask.askId,
      draft: { choice: 0 },
    })
    state = viewerReducer(state, { type: "lock", askId: old[0]!.ask.askId, listed: old })
    const replaced = listOf("k2")
    state = viewerReducer(state, { type: "listed", listed: replaced })
    expect(state.locks).toEqual({})
    expect(canSend(state, replaced, "c1", "k2")).toBe(false)
  })

  it("takes a decided page back with Change, keeping its pick as the draft", () => {
    const listed = listOf("k1")
    const first = listed[0]!
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, {
      type: "draft",
      askId: first.ask.askId,
      draft: { choice: 1 },
    })
    state = viewerReducer(state, { type: "lock", askId: first.ask.askId, listed })
    state = viewerReducer(state, { type: "unlock", askId: first.ask.askId, listed })
    expect(locked(state, first)).toBe(false)
    expect(state.drafts[first.ask.askId]).toEqual({ choice: 1 })
  })

  it("leaves an optional page unanswered and out of the answer, never a required one", () => {
    const listed = waitingDecisions([
      session("c1", [question("k1", ["scope", "when"], ["scope"])]),
    ])
    const [first, second] = listed as [WaitingDecision, WaitingDecision]
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, { type: "lock", askId: first.ask.askId, listed })
    expect(locked(state, first)).toBe(false)
    state = viewerReducer(state, { type: "lock", askId: second.ask.askId, listed })
    expect(locked(state, second)).toBe(true)
    expect(state.locks[second.ask.askId]?.draft).toEqual({ none: true })
    state = viewerReducer(state, {
      type: "draft",
      askId: first.ask.askId,
      draft: { choice: 0 },
    })
    state = viewerReducer(state, { type: "lock", askId: first.ask.askId, listed })
    expect(canSend(state, listed, "c1", "k1")).toBe(true)
    expect(questionAnswer(state, listed, "k1")).toEqual([
      { key: "scope", values: ["scope-a"] },
    ])
    state = viewerReducer(state, { type: "unlock", askId: second.ask.askId, listed })
    state = viewerReducer(state, {
      type: "draft",
      askId: second.ask.askId,
      draft: { own: "  " },
    })
    state = viewerReducer(state, { type: "lock", askId: second.ask.askId, listed })
    expect(state.locks[second.ask.askId]?.draft).toEqual({ none: true })
  })

  it("never lets a question go with nothing answered: the last Leave it waits, Skip still goes", () => {
    const listed = waitingDecisions([session("c1", [question("k1")])])
    const [first, second] = listed as [WaitingDecision, WaitingDecision]
    let state = openViewer(listed, undefined)
    state = viewerReducer(state, { type: "lock", askId: first.ask.askId, listed })
    expect(locked(state, first)).toBe(true)
    expect(canLock(state, listed, second.ask.askId)).toBe(false)
    state = viewerReducer(state, { type: "lock", askId: second.ask.askId, listed })
    expect(locked(state, second)).toBe(false)
    expect(canSend(state, listed, "c1", "k1")).toBe(false)
    expect(canDecline(state, listed, "c1", "k1")).toBe(true)
    state = viewerReducer(state, {
      type: "draft",
      askId: second.ask.askId,
      draft: { own: "next week" },
    })
    expect(canLock(state, listed, second.ask.askId)).toBe(true)
  })
})
