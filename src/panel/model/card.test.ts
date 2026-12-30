import { describe, expect, it } from "vitest"
import {
  cardNext,
  leaves,
  noCard,
  QUESTION_MS,
  shownCard,
  staysFor,
  type CardAsk,
  type CardEvent,
  type CardLine,
  type CardState,
  type HeldTurn,
} from "./card"

const from = (turn: string): HeldTurn => ({ turn, near: { x: 5, y: 6 } })
const ask = (askId: string): CardAsk => ({
  askId,
  question: "Which size?",
  choices: [
    { label: "S", means: "Small" },
    { label: "M", means: "Medium" },
  ],
})
const line = { text: "Here", at: { x: 1, y: 2 } }
const STAYS = staysFor(line)
const marked: CardLine = {
  text: "This one",
  marks: [{ kind: "circle", from: { x: 1, y: 2 }, to: { x: 3, y: 4 } }],
}
const drawn: CardLine = {
  text: "First",
  drawing: { parts: [], steps: [{}, { text: "Second" }] },
}

interface World {
  readonly now: number
  readonly state: CardState
  readonly fields: readonly string[]
  readonly ended: readonly string[]
  readonly sending: readonly { askId: string; turn: string }[]
}

type Step =
  | Exclude<CardEvent, { kind: "closed" | "picked" | "stepped" | "movedOn" }>
  | { kind: "close" | "pick" | "next" | "back" | "move-on"; old: boolean }

const TURNS = ["one", "two"] as const

function steps({ fields, ended, sending, state }: World): Step[] {
  const listed = state.asks.map(({ askId }) => askId)
  return [
    ...fields
      .filter((turn) => !ended.includes(turn))
      .flatMap((turn): Step[] => [
        { kind: "said", from: from(turn), line },
        ...(turn === "one" ? [marked, drawn] : []).map((line): Step => ({
          kind: "said",
          from: from(turn),
          line,
        })),
        { kind: "ended", from: from(turn) },
        { kind: "ended", from: from(turn), askId: `ask-${turn}` },
      ]),
    ...TURNS.map((turn) => `ask-${turn}`)
      .filter((askId) => !state.gone.includes(askId))
      .map((askId): Step => ({
        kind: "asks",
        asks: listed.includes(askId)
          ? state.asks.filter((each) => each.askId !== askId)
          : [...state.asks, ask(askId)],
      })),
    ...sending.flatMap((sent): Step[] => [
      { kind: "sent", askId: sent.askId },
      { kind: "not-sent", ...sent },
    ]),
    { kind: "close", old: false },
    { kind: "close", old: true },
    { kind: "pick", old: false },
    { kind: "pick", old: true },
    ...(["next", "back", "move-on"] as const).flatMap((kind): Step[] => [
      { kind, old: false },
      { kind, old: true },
    ]),
    { kind: "mouse", number: state.number, isOver: !state.isUnderMouse },
    { kind: "mouse", number: state.number - 1, isOver: !state.isUnderMouse },
    { kind: "time" },
    { kind: "new-ask" },
    { kind: "lost" },
  ]
}

const eventOf = (step: Step, { number }: CardState): CardEvent => {
  switch (step.kind) {
    case "close":
      return { kind: "closed", number: number - Number(step.old) }
    case "pick":
      return { kind: "picked", label: "M", number: number - Number(step.old) }
    case "next":
    case "back":
      return { kind: "stepped", to: step.kind, number: number - Number(step.old) }
    case "move-on":
      return { kind: "movedOn", number: number - Number(step.old) }
    default:
      return step
  }
}

const key = ({ state, fields, ended, sending }: World) =>
  JSON.stringify(
    [state, [...fields].sort(), [...ended].sort(), sending],
    (name: string, value: unknown) => {
      if (name === "number") return 0
      return name === "leavesAt" ? value !== null : value
    },
  )

function walk(check: (before: World, step: Step, after: World) => void): number {
  const start: World = { now: 0, state: noCard, fields: TURNS, ended: [], sending: [] }
  const seen = new Set([key(start)])
  const queue = [start]
  for (let world = queue.shift(); world; world = queue.shift()) {
    for (const step of steps(world)) {
      const now = step.kind === "time" ? (leaves(world.state) ?? world.now) : world.now
      const { state, effects } = cardNext(world.state, eventOf(step, world.state), now)
      let { fields, sending } = world
      const ended = step.kind === "ended" ? [...world.ended, step.from.turn] : world.ended
      if (step.kind === "sent" || step.kind === "not-sent") {
        const { askId } = step
        const back = sending.find((sent) => sent.askId === askId)
        sending = sending.filter((sent) => sent.askId !== askId)
        if (step.kind === "not-sent" && back) fields = [...fields, back.turn]
      }
      if (step.kind === "lost") fields = fields.filter((turn) => !ended.includes(turn))
      for (const effect of effects) {
        const turn = effect.do === "answer" ? effect.from.turn : effect.turn
        expect(fields, `${JSON.stringify(step)} lets go twice`).toContain(turn)
        fields = fields.filter((each) => each !== turn)
        if (effect.do === "answer") {
          expect(sending.map(({ askId }) => askId)).not.toContain(effect.askId)
          sending = [...sending, { askId: effect.askId, turn }]
        }
      }
      const after = { now, state, fields, ended, sending }
      check(world, step, after)
      if (!seen.has(key(after))) {
        seen.add(key(after))
        queue.push(after)
      }
    }
  }
  return seen.size
}

const lineOf = (state: CardState) => {
  const shown = shownCard(state)
  return shown?.kind === "line" ? shown : null
}

describe("the card on the screen", () => {
  it("[ONSCREEN-016|test] marks go with their card, and never come back to it", () => {
    walk(({ state: before }, step, { state }) => {
      const was = lineOf(before)
      const is = lineOf(state)
      if (is?.marks && is.number !== was?.number)
        expect(step).toMatchObject({ kind: "said", line: marked })
      if (is?.marks && is.number === was?.number) expect(was.marks).toBe(is.marks)
      if (step.kind === "move-on" && !step.old && was) {
        expect(is).toMatchObject({ number: was.number, text: was.text, step: was.step })
        expect(is?.marks).toBeUndefined()
      }
    })
  })

  it("[ONSCREEN-019|test] a step shows the same however it was reached, on its own card", () => {
    const texts = ["First", "Second"]
    walk(({ state: before }, step, { state }) => {
      const was = lineOf(before)
      const is = lineOf(state)
      if (is?.drawing) expect(is.text).toBe(texts[is.step])
      if (is && is.number !== was?.number) expect(is.step).toBe(0)
      if (!was || !("old" in step) || step.old) return
      if (step.kind !== "next" && step.kind !== "back") return
      expect(is?.number).toBe(was.number)
      expect(state.isUnderMouse).toBe(before.isUnderMouse)
      const to = step.kind === "next" ? (was.step + 1) % 2 : Math.max(0, was.step - 1)
      expect(is?.step).toBe(was.drawing ? to : 0)
    })
  })

  it("[ONSCREEN-010|test] a cross closes only the card it is on", () => {
    walk(({ state: before }, step, { state }) => {
      const was = shownCard(before)
      if ("old" in step && step.old) expect(state).toEqual(before)
      if (step.kind === "close" && !step.old && was)
        expect(shownCard(state)?.number).not.toBe(was.number)
      const is = shownCard(state)
      if (is && was && is.number === was.number) expect(is.kind).toBe(was.kind)
    })
  })

  it("[ONSCREEN-011|test] every card leaves by itself, but never from under the mouse", () => {
    walk(({ state: before, now }, step, { state }) => {
      const was = shownCard(before)
      const is = shownCard(state)
      const isSending = is?.kind === "question" && is.picked !== undefined
      if (is && !isSending && state.isUnderMouse) expect(leaves(state)).toBeNull()
      if (is && !isSending && !state.isUnderMouse) {
        expect(leaves(state)).toBeGreaterThanOrEqual(now)
        if (is.number !== was?.number)
          expect(leaves(state)).toBeGreaterThanOrEqual(
            now + (is.kind === "line" ? STAYS : QUESTION_MS),
          )
      }
      if (is && is.number !== was?.number) expect(state.isUnderMouse).toBe(false)
      if (was && step.kind === "time")
        expect(is?.number === was.number).toBe(leaves(before) === null)
      if (was && step.kind === "mouse") expect(is?.number).toBe(was.number)
      if (step.kind === "new-ask") expect(is).toBeNull()
      if (before.kept && !state.kept && was?.kind === "line")
        expect(["asks", "new-ask", "sent", "lost"]).toContain(step.kind)
    })
  })

  it("[ONSCREEN-012|test] every field ends once: kept for its question, sent on or let go", () => {
    const states = walk((_before, _step, { state, fields, ended, sending }) => {
      if (state.kept) expect(state.gone).not.toContain(state.kept.askId)
      const kept = fields.filter((turn) => ended.includes(turn))
      expect(kept).toEqual(
        state.kept && state.kept.picked === undefined ? [state.kept.turn] : [],
      )
      if (state.kept?.picked !== undefined)
        expect(sending.map(({ askId }) => askId)).toContain(state.kept.askId)
    })
    expect(states).toBeGreaterThan(400)
  })

  it("[ONSCREEN-012|test] an answer that was not sent can be picked again", () => {
    const run = (events: CardEvent[]) =>
      events.reduce((state, event) => cardNext(state, event, 0).state, noCard)
    const asked = run([
      { kind: "asks", asks: [ask("a")] },
      { kind: "ended", from: from("one"), askId: "a" },
    ])
    const picked: CardEvent = { kind: "picked", number: asked.number, label: "S" }
    const sending = cardNext(asked, picked, 0)
    expect(sending.effects).toEqual([
      { do: "answer", askId: "a", label: "S", from: from("one") },
    ])
    expect(cardNext(sending.state, picked, 0).effects).toEqual([])
    const back: CardEvent = { kind: "not-sent", askId: "a", turn: "one" }
    const failed = cardNext(sending.state, back, 0).state
    expect(shownCard(failed)).toMatchObject({ isFailed: true, picked: undefined })
    expect(cardNext(failed, picked, 0).effects).toHaveLength(1)
  })

  it("[ONSCREEN-019|test] every step brings all the lines, so the card keeps room for the longest", () => {
    const said = cardNext(noCard, { kind: "said", from: from("one"), line: drawn }, 0)
    const next: CardEvent = { kind: "stepped", number: said.state.number, to: "next" }
    for (const { state } of [said, cardNext(said.state, next, 0)])
      expect(lineOf(state)?.drawing?.steps.map(({ text }) => text)).toEqual([
        "First",
        "Second",
      ])
  })

  it("[ONSCREEN-019|test] a press on a step starts the twenty seconds again, but not under the mouse", () => {
    const said = cardNext(noCard, { kind: "said", from: from("one"), line: drawn }, 0)
    const { number } = said.state
    const next: CardEvent = { kind: "stepped", number, to: "next" }
    expect(leaves(cardNext(said.state, next, 5_000).state)).toBe(25_000)
    const over: CardEvent = { kind: "mouse", number, isOver: true }
    const under = cardNext(said.state, over, 1_000).state
    expect(leaves(cardNext(under, next, 5_000).state)).toBeNull()
  })

  it("[ONSCREEN-011|test] a longer line stays longer, up to twenty seconds", () => {
    expect(staysFor({ text: "a".repeat(10) })).toBe(4_600)
    expect(staysFor({ text: "a".repeat(280) })).toBe(20_000)
    expect(staysFor({ text: "a", copy: "b" })).toBe(20_000)
    expect(staysFor(marked)).toBe(20_000)
    expect(staysFor(drawn)).toBe(20_000)
    const asked = cardNext(noCard, { kind: "ended", from: from("one"), askId: "a" }, 5)
    expect(leaves(asked.state)).toBe(5 + QUESTION_MS)
  })
})
