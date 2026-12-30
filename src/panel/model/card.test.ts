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

interface World {
  readonly now: number
  readonly state: CardState
  readonly fields: readonly string[]
  readonly ended: readonly string[]
  readonly sending: readonly { askId: string; turn: string }[]
}

type Step =
  | Exclude<CardEvent, { kind: "closed" | "picked" }>
  | { kind: "close" | "pick"; old: boolean }

const TURNS = ["one", "two"] as const

function steps({ fields, ended, sending, state }: World): Step[] {
  const listed = state.asks.map(({ askId }) => askId)
  return [
    ...fields
      .filter((turn) => !ended.includes(turn))
      .flatMap((turn): Step[] => [
        { kind: "said", from: from(turn), line },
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

describe("the card on the screen", () => {
  it("[ONSCREEN-010|test] a cross closes only the card it is on", () => {
    walk(({ state: before }, step, { state }) => {
      const was = shownCard(before)
      if ((step.kind === "close" || step.kind === "pick") && step.old)
        expect(state).toEqual(before)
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

  it("[ONSCREEN-011|test] a longer line stays longer, up to twenty seconds", () => {
    expect(staysFor({ text: "a".repeat(10) })).toBe(4_600)
    expect(staysFor({ text: "a".repeat(280) })).toBe(20_000)
    expect(staysFor({ text: "a", copy: "b" })).toBe(20_000)
    const asked = cardNext(noCard, { kind: "ended", from: from("one"), askId: "a" }, 5)
    expect(leaves(asked.state)).toBe(5 + QUESTION_MS)
  })
})
