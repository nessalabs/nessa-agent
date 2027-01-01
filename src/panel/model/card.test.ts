import { describe, expect, it } from "vitest"
import {
  cardNext,
  GUESS_MS,
  leaves,
  noCard,
  onScreen,
  LONGEST_REPLY,
  TRIPS_MS,
  QUESTION_MS,
  REPLY_MS,
  REPLY_WAITS_MS,
  shownCard,
  staysFor,
  type CardAsk,
  type CardEvent,
  type CardLine,
  type CardState,
  type HeldTurn,
} from "./card"
import { toldAbout } from "./drawing"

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

const guessed: CardLine = {
  text: "How high?",
  drawing: {
    parts: [],
    steps: [{}, {}, { text: "Then it goes" }],
    guess: {
      way: "height",
      answer: 300,
      within: 40,
      right: "Yes",
      low: "Higher",
      high: "Lower",
    },
  },
}

const sign: CardLine = {
  text: "Take the 2",
  trips: {
    title: "To Atlantic Av",
    rows: [{ line: "2", color: "#ee352e", text: "Times Sq", time: "9:14" }],
    source: "mta.info",
  },
}

const asksBack: CardLine = { text: "Why does it go up?", reply: { tried: true } }

const clicking: CardLine = {
  text: "You asked me to send it.",
  at: { x: 3, y: 4 },
  click: { click: 7, app: "Mail", name: "Send", counts: false },
}

interface World {
  readonly now: number
  readonly state: CardState
  readonly fields: readonly string[]
  readonly ended: readonly string[]
  readonly sending: readonly { askId: string; turn: string }[]
  readonly replying: readonly string[]
}

type Step =
  | Exclude<
      CardEvent,
      { kind: "closed" | "picked" | "stepped" | "guessed" | "movedOn" | "replied" }
    >
  | {
      kind: "close" | "pick" | "guess" | "next" | "back" | "move-on" | "reply"
      old: boolean
    }

const TURNS = ["one", "two"] as const

function steps({ fields, ended, sending, replying, state }: World): Step[] {
  const listed = state.asks.map(({ askId }) => askId)
  return [
    ...fields
      .filter((turn) => !ended.includes(turn))
      .flatMap((turn): Step[] => [
        { kind: "said", from: from(turn), line },
        ...(turn === "one" ? [marked, drawn, guessed, clicking] : [asksBack]).map(
          (line): Step => ({
            kind: "said",
            from: from(turn),
            line,
          }),
        ),
        { kind: "ended", from: from(turn) },
        { kind: "ended", from: from(turn), isTaken: true },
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
    ...replying.flatMap((turn): Step[] => [
      { kind: "reply-over", turn },
      { kind: "reply-not-sent", turn },
    ]),
    ...TURNS.map((turn): Step => ({ kind: "spoken", turn })),
    { kind: "click-over", click: 7 },
    { kind: "click-over", click: 6 },
    { kind: "close", old: false },
    { kind: "close", old: true },
    { kind: "pick", old: false },
    { kind: "pick", old: true },
    ...(["guess", "next", "back", "move-on", "reply"] as const).flatMap(
      (kind): Step[] => [
        { kind, old: false },
        { kind, old: true },
      ],
    ),
    { kind: "attended", number: state.number, isAttended: !state.isAttended },
    { kind: "attended", number: state.number - 1, isAttended: !state.isAttended },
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
    case "guess":
      return { kind: "guessed", at: 500, number: number - Number(step.old) }
    case "reply":
      return { kind: "replied", text: " It floats ", number: number - Number(step.old) }
    case "move-on":
      return { kind: "movedOn", number: number - Number(step.old) }
    default:
      return step
  }
}

const key = ({ state, fields, ended, sending, replying }: World) =>
  JSON.stringify(
    [state, [...fields].sort(), [...ended].sort(), sending, replying],
    (name: string, value: unknown) => {
      if (name === "number") return 0
      return name === "leavesAt" ? value !== null : value
    },
  )

type Taken = readonly [before: World, step: Step, after: World]

function everyStep(): { taken: readonly Taken[]; states: number } {
  const taken: Taken[] = []
  const start: World = {
    now: 0,
    state: noCard,
    fields: TURNS,
    ended: [],
    sending: [],
    replying: [],
  }
  const seen = new Set([key(start)])
  const queue = [start]
  for (let world = queue.shift(); world; world = queue.shift()) {
    for (const step of steps(world)) {
      const now = step.kind === "time" ? (leaves(world.state) ?? world.now) : world.now
      const { state, effects } = cardNext(world.state, eventOf(step, world.state), now)
      let { fields, sending, replying } = world
      const ended = step.kind === "ended" ? [...world.ended, step.from.turn] : world.ended
      if (step.kind === "sent" || step.kind === "not-sent") {
        const { askId } = step
        const back = sending.find((sent) => sent.askId === askId)
        sending = sending.filter((sent) => sent.askId !== askId)
        if (step.kind === "not-sent" && back) fields = [...fields, back.turn]
      }
      if (step.kind === "reply-over" || step.kind === "reply-not-sent") {
        expect(replying).toContain(step.turn)
        replying = replying.filter((turn) => turn !== step.turn)
        if (step.kind === "reply-not-sent") fields = [...fields, step.turn]
      }
      if (step.kind === "lost") fields = fields.filter((turn) => !ended.includes(turn))
      for (const effect of effects) {
        const turn = effect.do === "let-go" ? effect.turn : effect.from.turn
        expect(fields, `${JSON.stringify(step)} lets go twice`).toContain(turn)
        fields = fields.filter((each) => each !== turn)
        if (effect.do === "answer") {
          expect(sending.map(({ askId }) => askId)).not.toContain(effect.askId)
          sending = [...sending, { askId: effect.askId, turn }]
        }
        if (effect.do === "reply") {
          expect(effect.text).toBe("It floats")
          replying = [...replying, turn]
        }
      }
      const after = { now, state, fields, ended, sending, replying }
      taken.push([world, step, after])
      if (!seen.has(key(after))) {
        seen.add(key(after))
        queue.push(after)
      }
    }
  }
  return { taken, states: seen.size }
}

let walked: ReturnType<typeof everyStep> | null = null

function walk(check: (...taken: Taken) => unknown): number {
  walked ??= everyStep()
  for (const taken of walked.taken) check(...taken)
  return walked.states
}

const lineOf = (state: CardState) => {
  const shown = shownCard(state)
  return shown?.kind === "line" ? shown : null
}

describe("the card on the screen", { timeout: 30_000 }, () => {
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
        expect(is?.at).toBeUndefined()
      }
      const [asked, still] = [shownCard(before), shownCard(state)]
      if (step.kind === "move-on" && !step.old && asked?.kind === "question")
        expect(still).toEqual({ ...asked, at: undefined })
    })
  })

  it("[ONSCREEN-038|test] a pointer that left, or that an older picture placed, does not come back with a question", () => {
    const turn = from("one")
    const questioned = (events: readonly ((number: number) => CardEvent)[]) => {
      const said: CardEvent = { kind: "said", from: turn, line }
      const asked: CardEvent[] = [
        { kind: "asks", asks: [ask("ask-one")] },
        { kind: "ended", from: turn, askId: "ask-one" },
      ]
      let { state } = cardNext(noCard, said, 0)
      for (const event of events) ({ state } = cardNext(state, event(state.number), 0))
      for (const event of asked) ({ state } = cardNext(state, event, 0))
      ;({ state } = cardNext(state, { kind: "closed", number: state.number }, 0))
      return shownCard(state)
    }
    const question = { kind: "question" }
    expect(questioned([])).toMatchObject({ ...question, at: line.at })
    const other: CardEvent = { kind: "looked", turn: "two" }
    expect(questioned([() => other])).toMatchObject({ ...question, at: line.at })
    const left = (number: number): CardEvent => ({ kind: "movedOn", number })
    const looked: CardEvent = { kind: "looked", turn: "one" }
    for (const gone of [left, () => looked])
      expect(questioned([gone])).toMatchObject({ ...question, at: undefined })
  })

  it("[ONSCREEN-039|test] what is told of the screen is what the card shows, and nothing without one", () => {
    const bodies = new Set<string | undefined>()
    const states = new Map<string, CardState>()
    walk((_, __, { state }) => states.set(JSON.stringify(state), state))
    for (const state of states.values()) {
      const card = shownCard(state)
      const told = onScreen(state)
      expect(told === null).toBe(card === null)
      if (!card || !told) continue
      bodies.add(told.body)
      expect(told.at).toEqual(card.at)
      if (card.kind === "question") {
        expect(told).toMatchObject({ body: "question", text: card.ask.question })
        continue
      }
      if (card.kind === "click") {
        expect(told).toMatchObject({ body: "click", text: card.reason })
        continue
      }
      expect(told).toMatchObject({ text: card.text })
      expect(told.marks).toEqual(card.marks)
      expect(told.guess).toBe(card.guess)
      expect(told.step).toBe(card.drawing ? card.step + 1 : undefined)
    }
    expect(bodies).toEqual(new Set([undefined, "drawing", "question", "click"]))
    const saying = (line: CardLine) =>
      onScreen(cardNext(noCard, { kind: "said", from: from("one"), line }, 0).state)
    expect(saying(sign)).toEqual({
      near: { x: 5, y: 6 },
      text: "Take the 2",
      body: "trips",
    })
    const long = saying({ text: "\u{1f600}".repeat(400) })
    expect([...(long?.text ?? "")]).toHaveLength(280)
  })

  it("[ONSCREEN-019|test] a step shows the same however it was reached, on its own card", () => {
    const texts = {
      [2]: ["First", "Second"],
      [3]: ["How high?", "Higher", "Then it goes"],
    }
    walk(({ state: before }, step, { state }) => {
      const was = lineOf(before)
      const is = lineOf(state)
      const { length = 0 } = is?.drawing?.steps ?? []
      if (is?.drawing)
        expect(is.text).toBe(length === 2 || length === 3 ? texts[length][is.step] : "")
      if (is && is.number !== was?.number) expect(is.step).toBe(0)
      if (!was || !("old" in step) || step.old) return
      if (step.kind !== "next" && step.kind !== "back") return
      expect(is?.number).toBe(was.number)
      expect(state.isAttended).toBe(before.isAttended)
      const to =
        step.kind === "next" ? (was.step + 1) % length : Math.max(0, was.step - 1)
      const isOpen = was.drawing?.guess === undefined || was.guess !== undefined
      expect(is?.step).toBe(was.drawing && isOpen ? to : 0)
    })
  })

  it("[ONSCREEN-021|test] no step after the first shows before the one guess", () => {
    const states = new Set<string>()
    walk(({ state: before }, step, { state }) => {
      const was = lineOf(before)
      const is = lineOf(state)
      if (!is?.drawing?.guess) return expect(is?.guess).toBeUndefined()
      states.add(`${is.guess} ${is.step}`)
      if (is.guess === undefined) expect(is.step).toBe(0)
      if (is.number !== was?.number) return expect(is.guess).toBeUndefined()
      const isGuess = step.kind === "guess" && !step.old && was.guess === undefined
      expect(is.guess).toBe(isGuess ? 500 : was.guess)
      if (isGuess) expect(is).toMatchObject({ step: 1, text: "Higher" })
    })
    expect([...states].sort()).toEqual(["500 0", "500 1", "500 2", "undefined 0"])
  })

  it("[ONSCREEN-021|test] a guess has a minute, and then the drawing its twenty seconds", () => {
    const { state } = cardNext(
      noCard,
      { kind: "said", from: from("one"), line: guessed },
      0,
    )
    expect(leaves(state)).toBe(GUESS_MS)
    const guess: CardEvent = { kind: "guessed", number: state.number, at: 300 }
    expect(leaves(cardNext(state, guess, 1_000).state)).toBe(21_000)
    const over: CardEvent = { kind: "attended", number: state.number, isAttended: true }
    expect(
      leaves(cardNext(cardNext(state, over, 0).state, guess, 1_000).state),
    ).toBeNull()
  })

  it("[ONSCREEN-025|test|a-minute] a station sign stays a minute, and another one after the mouse left", () => {
    const { state } = cardNext(noCard, { kind: "said", from: from("one"), line: sign }, 0)
    expect(leaves(state)).toBe(TRIPS_MS)
    expect(shownCard(state)).toMatchObject(sign)
    const mouse = (isAttended: boolean): CardEvent => ({
      kind: "attended",
      number: state.number,
      isAttended,
    })
    const over = cardNext(state, mouse(true), 1_000).state
    expect(leaves(over)).toBeNull()
    expect(leaves(cardNext(over, mouse(false), 5_000).state)).toBe(5_000 + TRIPS_MS)
  })

  it("[ONSCREEN-021|test] low is below the answer or left of it", () => {
    const guess = guessed.drawing?.guess
    if (!guess) throw new Error("there is a guess")
    const told = (way: "height" | "across", at: number) =>
      toldAbout(at, { ...guess, way })
    expect([259, 260, 340, 341].map((at) => told("height", at))).toEqual([
      "Lower",
      "Yes",
      "Yes",
      "Higher",
    ])
    expect([259, 260, 340, 341].map((at) => told("across", at))).toEqual([
      "Higher",
      "Yes",
      "Yes",
      "Lower",
    ])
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
      const isSending =
        is?.kind === "question"
          ? is.picked !== undefined
          : is?.kind === "click" || is?.reply?.phase === "sending"
      if (is && !isSending && state.isAttended) expect(leaves(state)).toBeNull()
      if (is && !isSending && !state.isAttended) {
        expect(leaves(state)).toBeGreaterThanOrEqual(now)
        if (is.number !== was?.number)
          expect(leaves(state)).toBeGreaterThanOrEqual(
            now + (is.kind === "line" ? STAYS : QUESTION_MS),
          )
      }
      if (is && is.number !== was?.number) expect(state.isAttended).toBe(false)
      if (was && step.kind === "time")
        expect(is?.number === was.number).toBe(leaves(before) === null)
      if (was && step.kind === "attended") expect(is?.number).toBe(was.number)
      if (step.kind === "new-ask") expect(is).toBeNull()
      if (before.kept && !state.kept && was?.kind === "line")
        expect(["asks", "new-ask", "sent", "lost"]).toContain(step.kind)
    })
  })

  it("[ONSCREEN-031|test|until-it-is-over] a card that asks about a click stays until the click is over", () => {
    walk(({ state: before }, step, { state }) => {
      const was = shownCard(before)
      const is = shownCard(state)
      if (is?.kind === "click") {
        expect(step.kind === "ended" && step.from.turn === is.turn).toBe(false)
        expect(leaves(state)).toBeNull()
        expect(is).toMatchObject({ name: "Send", reason: clicking.text, at: clicking.at })
      }
      if (was?.kind !== "click" || is?.number === was.number) return
      const isOver = step.kind === "click-over" && step.click === 7
      if (!isOver)
        expect(["said", "close", "new-ask", "lost", "ended"]).toContain(step.kind)
    })
  })

  it("[ONSCREEN-012|test] every field ends once: kept for its question, sent on or let go", () => {
    const states = walk((_before, _step, { state, fields, ended, sending }) => {
      if (state.kept) expect(state.gone).not.toContain(state.kept.askId)
      const kept = fields.filter((turn) => ended.includes(turn))
      const { line } = state
      const waiting =
        state.kept && state.kept.picked === undefined ? [state.kept.turn] : []
      const open = line?.reply?.phase === "open" ? [line.from.turn] : []
      expect([...kept].sort()).toEqual([...waiting, ...open].sort())
      if (state.kept?.picked !== undefined)
        expect(sending.map(({ askId }) => askId)).toContain(state.kept.askId)
    })
    expect(states).toBeGreaterThan(400)
  })

  it("[ONSCREEN-022|test] a reply opens when its turn is over, and is sent once at a time", () => {
    const phases = new Set<string>()
    walk(({ state: before, replying: were }, step, { state, ended, replying }) => {
      const was = lineOf(before)
      const is = lineOf(state)
      const isSame = is?.number === was?.number
      expect(new Set(replying).size).toBe(replying.length)
      if (replying.length > were.length)
        expect([step.kind, was?.reply?.phase]).toEqual(["reply", "open"])
      if (!is?.reply) return
      const { phase, isFailed } = is.reply
      phases.add(`${phase} ${isFailed}`)
      expect(ended.includes(is.turn)).toBe(phase !== "waiting")
      expect(replying.includes(is.turn)).toBe(phase === "sending")
      if (!isSame) expect(phase).toBe("waiting")
      if (isSame && phase !== was?.reply?.phase)
        expect(step.kind).toBe(
          { waiting: "", open: isFailed ? "reply-not-sent" : "ended", sending: "reply" }[
            phase
          ],
        )
      if (step.kind === "spoken" && step.turn === is.turn) expect(phase).toBe("sending")
      expect(step.kind).not.toBe("lost")
      expect(step.kind).not.toBe("new-ask")
    })
    expect([...phases].sort()).toEqual([
      "open false",
      "open true",
      "sending false",
      "waiting false",
    ])
  })

  it("[ONSCREEN-022|test] a reply waits for its turn, then has a minute, and stays while it is sent", () => {
    const run = (events: ((number: number) => CardEvent)[]) =>
      events.reduce(
        (state, event) => cardNext(state, event(state.number), 1_000).state,
        noCard,
      )
    const said = () => ({ kind: "said", from: from("two"), line: asksBack }) as const
    const over = () => ({ kind: "ended", from: from("two") }) as const
    const attended = (isAttended: boolean) => (number: number) =>
      ({ kind: "attended", number, isAttended }) as const
    const reply = (number: number) => ({ kind: "replied", number, text: "Up" }) as const
    expect(leaves(run([said]))).toBe(1_000 + REPLY_WAITS_MS)
    expect(leaves(run([said, over]))).toBe(1_000 + REPLY_MS)
    expect(leaves(run([said, attended(true), over]))).toBeNull()
    expect(leaves(run([said, attended(true), over, attended(false)]))).toBe(61_000)
    const sending = [said, over, reply, attended(true), attended(false)]
    expect(leaves(run(sending))).toBeNull()
    const open = run([said, over])
    for (const text of [" \n", "é".repeat(LONGEST_REPLY + 1)])
      expect(cardNext(open, { kind: "replied", number: open.number, text }, 0)).toEqual({
        state: open,
        effects: [],
      })
    const asked = run([said, () => ({ ...over(), askId: "a" })])
    expect(lineOf(asked)?.reply).toBeUndefined()
    expect(leaves(asked)).toBe(1_000 + staysFor(asksBack))
    expect(asked.kept?.askId).toBe("a")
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
    const over: CardEvent = { kind: "attended", number, isAttended: true }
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

describe("a card the agent writes", () => {
  const spot = { x: 1, y: 2 }
  const stroke = { kind: "line", from: spot, to: { x: 9, y: 9 }, path: [spot] } as const
  const wrote = (
    id: string,
    given: CardLine,
    isOver = false,
    turn = "turn",
  ): CardEvent => ({ kind: "wrote", from: from(turn), id, line: given, isOver })
  const after = (events: readonly CardEvent[], now = 0) =>
    events.reduce((state, event) => cardNext(state, event, now).state, noCard)

  const choices = [
    { label: "Tomorrow", means: "" },
    { label: "Tonight", means: "" },
  ]
  const ended: CardEvent = { kind: "ended", from: from("turn") }

  it("[ONSCREEN-040|test|one-card-grows] is one card that grows, stays while it is written, and leaves by itself after", () => {
    const begun = after([wrote("a", { text: "Here" })])
    expect(leaves(begun)).toBeNull()
    expect(shownCard(begun)).toMatchObject({ number: 1, isWriting: true })
    const grown = after([
      wrote("a", { text: "Here" }),
      wrote("a", { text: "Here it is.", marks: [stroke], at: spot }, true),
    ])
    expect(shownCard(grown)).toMatchObject({
      number: 1,
      text: "Here it is.",
      marks: [stroke],
      at: spot,
      isWriting: false,
    })
    expect(leaves(grown)).toBe(20_000)
    expect(shownCard(after([wrote("a", line), wrote("b", line)]))?.number).toBe(2)
  })

  it("[ONSCREEN-041|test|closed-stays-closed] a card that was closed, replaced or left does not come back while its block goes on", () => {
    const more = wrote("a", { text: "Here it is." })
    for (const event of [
      { kind: "closed", number: 1 },
      { kind: "new-ask" },
      { kind: "lost" },
      { kind: "said", from: from("other"), line: { text: "Newer" } },
      wrote("b", { text: "Newer" }),
    ] as const) {
      const state = after([wrote("a", { text: "Here" }), event])
      expect(shownCard(cardNext(state, more, 1).state)).toEqual(shownCard(state))
    }
  })

  it("[ONSCREEN-016|test|moved-while-written] marks that left do not come back with the next line", () => {
    const state = after([
      wrote("a", { text: "Here", marks: [stroke], at: spot }),
      { kind: "movedOn", number: 1 },
      wrote("a", { text: "Here it is.", marks: [stroke, stroke], at: spot }, true),
    ])
    expect(shownCard(state)).toMatchObject({ text: "Here it is." })
    expect(shownCard(state)).toMatchObject({ marks: undefined, at: undefined })
  })

  it("[ONSCREEN-041|test|ends-with-its-turn] a block that is cut off with its turn leaves with it, and a whole one stays for its time", () => {
    const text = "Here"
    for (const given of [{ text }, { text, choices }]) {
      const cut = cardNext(after([wrote("a", given)]), ended, 1)
      expect(shownCard(cut.state)).toBeNull()
      expect(cut.effects).toEqual([{ do: "let-go", turn: "turn" }])
    }
    const whole = after([wrote("a", { text }, true), ended])
    expect(shownCard(whole)).toMatchObject({ text, isWriting: false })
    expect(leaves(whole)).toBe(staysFor({ text }))
  })

  const asked = wrote("a", { text: "When?", choices }, true)
  const picks = (label: string, number = 1): CardEvent => ({
    kind: "picked",
    number,
    label,
  })

  it("[ONSCREEN-045|test|one-pick] a choice counts once, when the turn is over, and is the next message", () => {
    for (const state of [after([asked]), after([asked, ended, picks("Tomorrow")])])
      expect(cardNext(state, picks("Tonight"), 1).effects).toEqual([])
    const open = after([asked, ended])
    for (const event of [picks("Never"), picks("Tonight", 9)])
      expect(cardNext(open, event, 1).effects).toEqual([])
    const sent = cardNext(open, picks("Tonight"), 1)
    expect(sent.effects).toEqual([{ do: "reply", text: "Tonight", from: from("turn") }])
    expect(shownCard(sent.state)).toMatchObject({ picked: "Tonight" })
    const failed = cardNext(sent.state, { kind: "reply-not-sent", turn: "turn" }, 2).state
    expect(shownCard(failed)).toMatchObject({
      picked: undefined,
      reply: { phase: "open", isFailed: true },
    })
    const over = cardNext(sent.state, { kind: "reply-over", turn: "turn" }, 2).state
    expect(shownCard(over)).toBeNull()
  })

  it("[ONSCREEN-045|test|let-go-once] choices that are closed or time out let the field go", () => {
    const open = after([asked, ended])
    const gone = [{ do: "let-go", turn: "turn" }]
    expect(cardNext(open, { kind: "closed", number: 1 }, 1).effects).toEqual(gone)
    expect(cardNext(open, { kind: "time" }, REPLY_MS).effects).toEqual(gone)
    const passed = cardNext(after([asked]), { ...ended, isTaken: true }, 0)
    expect(passed.effects).toEqual(gone)
    expect(shownCard(passed.state)).toMatchObject({ choices: undefined })
  })

  it("[ONSCREEN-039|test|tells-only-marks] the agent hears of no more than the protocol can carry", () => {
    const circle = {
      kind: "circle",
      from: spot,
      to: { x: 5, y: 5 },
      color: "red",
    } as const
    const marks = [stroke, ...Array.from({ length: 7 }, () => circle)]
    expect(onScreen(after([wrote("a", { text: "", marks })]))).toEqual({
      near: { x: 5, y: 6 },
      text: "A drawing without words.",
      marks: Array.from({ length: 5 }, () => ({
        kind: "circle",
        from: spot,
        to: { x: 5, y: 5 },
      })),
    })
  })
})
