import { MARKS, type Mark, type Spot, type Stroke } from "../../sketch"
import { toldAbout, type Drawing } from "./drawing"

export type { Spot } from "../../sketch"

export interface Trips {
  readonly title: string
  readonly rows: readonly {
    readonly line: string
    readonly color: string
    readonly letters?: "white" | "black"
    readonly text: string
    readonly time?: string
    readonly note?: string
  }[]
  readonly source: string
}

export interface CardClick {
  readonly click: number
  readonly app: string
  readonly name: string
  readonly counts: boolean
}

export interface CardLine {
  readonly text: string
  readonly at?: Spot
  readonly copy?: string
  readonly marks?: readonly Stroke[]
  readonly choices?: readonly CardChoice[]
  readonly drawing?: Drawing
  readonly trips?: Trips
  readonly reply?: { readonly tried?: boolean }
  readonly click?: CardClick
}

export interface CardReply {
  readonly isTried: boolean
  readonly phase: "waiting" | "open" | "sending"
  readonly isFailed: boolean
}

export interface CardChoice {
  readonly label: string
  readonly means: string
}

export interface CardAsk {
  readonly askId: string
  readonly question: string
  readonly choices: readonly CardChoice[]
}

export interface HeldTurn {
  readonly turn: string
  readonly near: Spot
}

interface Kept extends HeldTurn {
  readonly askId: string
  readonly at?: Spot
  readonly picked?: string
  readonly isFailed: boolean
  readonly leavesAt: number | null
}

interface Said extends Omit<CardLine, "reply"> {
  readonly reply?: CardReply
  readonly picked?: string
  readonly written?: {
    readonly id: string
    readonly isOver: boolean
    readonly isMoved: boolean
  }
  readonly from: HeldTurn
  readonly step: number
  readonly guess?: number
  readonly leavesAt: number | null
}

export interface CardState {
  readonly number: number
  readonly line: Said | null
  readonly kept: Kept | null
  readonly begun: readonly string[]
  readonly asks: readonly CardAsk[]
  readonly gone: readonly string[]
  readonly pointed: { readonly turn: string; readonly at: Spot } | null
  readonly isAttended: boolean
}

export type CardEvent =
  | { readonly kind: "said"; readonly from: HeldTurn; readonly line: CardLine }
  | {
      readonly kind: "wrote"
      readonly from: HeldTurn
      readonly id: string
      readonly line: CardLine
      readonly isOver: boolean
    }
  | {
      readonly kind: "ended"
      readonly from: HeldTurn
      readonly askId?: string
      readonly isTaken?: boolean
    }
  | { readonly kind: "asks"; readonly asks: readonly CardAsk[] }
  | { readonly kind: "closed"; readonly number: number }
  | { readonly kind: "picked"; readonly number: number; readonly label: string }
  | { readonly kind: "stepped"; readonly number: number; readonly to: "next" | "back" }
  | { readonly kind: "guessed"; readonly number: number; readonly at: number }
  | { readonly kind: "movedOn"; readonly number: number }
  | { readonly kind: "looked"; readonly turn: string }
  | { readonly kind: "sent"; readonly askId: string }
  | { readonly kind: "not-sent"; readonly askId: string; readonly turn: string }
  | { readonly kind: "replied"; readonly number: number; readonly text: string }
  | { readonly kind: "reply-over"; readonly turn: string }
  | { readonly kind: "click-over"; readonly click: number }
  | { readonly kind: "reply-not-sent"; readonly turn: string }
  | { readonly kind: "spoken"; readonly turn: string }
  | { readonly kind: "attended"; readonly number: number; readonly isAttended: boolean }
  | { readonly kind: "time" }
  | { readonly kind: "new-ask" }
  | { readonly kind: "lost" }

export type CardEffect =
  | { readonly do: "let-go"; readonly turn: string }
  | {
      readonly do: "answer"
      readonly askId: string
      readonly label: string
      readonly from: HeldTurn
    }
  | { readonly do: "reply"; readonly text: string; readonly from: HeldTurn }

interface Shown {
  readonly number: number
  readonly turn: string
  readonly near: Spot
  readonly at?: Spot
}

export type CardShown =
  | (Shown &
      Omit<CardLine, "at" | "reply" | "click"> & {
        readonly kind: "line"
        readonly reply?: CardReply
        readonly picked?: string
        readonly isWriting: boolean
        readonly step: number
        readonly guess?: number
      })
  | (Shown & CardClick & { readonly kind: "click"; readonly reason: string })
  | (Shown & {
      readonly kind: "question"
      readonly ask: CardAsk
      readonly picked?: string
      readonly isFailed: boolean
    })

export const noCard: CardState = {
  number: 0,
  line: null,
  kept: null,
  begun: [],
  asks: [],
  gone: [],
  pointed: null,
  isAttended: false,
}

const LINE_MS = 4_000
const LETTER_MS = 60
const LONGEST_MS = 20_000
export const QUESTION_MS = 60_000
export const GUESS_MS = 60_000
export const TRIPS_MS = 60_000
export const REPLY_MS = 60_000
export const REPLY_WAITS_MS = 600_000
export const LONGEST_REPLY = 1_000
const REMEMBERED = 8

export function staysFor({
  text,
  copy,
  marks,
  drawing,
  trips,
}: Omit<CardLine, "reply">): number {
  if (trips) return TRIPS_MS
  if (copy !== undefined || marks || drawing) return LONGEST_MS
  return Math.min(LINE_MS + LETTER_MS * [...text].length, LONGEST_MS)
}

const isAsking = ({ drawing, guess }: Said): boolean =>
  drawing?.guess !== undefined && guess === undefined

const REPLY_STAYS = { waiting: REPLY_WAITS_MS, open: REPLY_MS, sending: Infinity }

function stays(line: Said): number {
  if (line.click || line.written?.isOver === false) return Infinity
  if (line.reply) return REPLY_STAYS[line.reply.phase]
  return isAsking(line) ? GUESS_MS : staysFor(line)
}

export function shownCard({ number, line, kept, asks }: CardState): CardShown | null {
  if (line) {
    const { copy, at, from, marks, choices, picked, drawing, trips } = line
    const { step, guess, reply, written } = line
    if (line.click)
      return { ...line.click, kind: "click", number, ...from, at, reason: line.text }
    const text = drawing?.steps[step]?.text ?? line.text
    return {
      kind: "line",
      number,
      ...from,
      text,
      copy,
      at,
      marks,
      choices,
      picked,
      isWriting: written?.isOver === false,
      drawing,
      trips,
      step,
      guess,
      reply,
    }
  }
  const ask = kept && asks.find(({ askId }) => askId === kept.askId)
  if (!ask) return null
  const { turn, near, at, picked, isFailed } = kept
  return { kind: "question", number, turn, near, at, ask, picked, isFailed }
}

export interface OnScreen {
  readonly near: Spot
  readonly text: string
  readonly body?: "drawing" | "trips" | "question" | "click"
  readonly at?: Spot
  readonly marks?: Mark[]
  readonly step?: number
  readonly guess?: number
}

const LONGEST_SHOWN = 280
const MOST_SHOWN = 5
const NO_WORDS = "A drawing without words."
const cut = (text: string) => [...text].slice(0, LONGEST_SHOWN).join("")

const isMark = (stroke: Stroke): stroke is Mark =>
  (MARKS as readonly string[]).includes(stroke.kind)

const marksOf = (strokes: readonly Stroke[] = []): Mark[] =>
  strokes
    .filter(isMark)
    .slice(0, MOST_SHOWN)
    .map(({ kind, from, to, label }) => ({ kind, from, to, ...(label ? { label } : {}) }))

export function onScreen(state: CardState): OnScreen | null {
  const card = shownCard(state)
  if (!card) return null
  const at = { near: card.near, ...(card.at ? { at: card.at } : {}) }
  if (card.kind === "question")
    return { text: cut(card.ask.question), body: "question", ...at }
  if (card.kind === "click") return { text: cut(card.reason), body: "click", ...at }
  const { text, drawing, trips, step, guess } = card
  const marks = marksOf(card.marks)
  return {
    text: cut(text) || NO_WORDS,
    ...(trips ? { body: "trips" } : {}),
    ...at,
    ...(marks.length ? { marks } : {}),
    ...(drawing ? { body: "drawing", step: step + 1 } : {}),
    ...(guess === undefined ? {} : { guess }),
  }
}

const cardKey = (state: CardState): string | null =>
  state.line ? "line" : (shownCard(state) && state.kept?.askId) || null

export function leaves({ line, kept }: CardState): number | null {
  if (line) return line.leavesAt
  return kept && kept.picked === undefined ? kept.leavesAt : null
}

const letGo = (kept: Kept | null): CardEffect[] =>
  kept && kept.picked === undefined ? [{ do: "let-go", turn: kept.turn }] : []

const dropped = (line: Said | null): CardEffect[] =>
  line?.reply?.phase === "open" ? [{ do: "let-go", turn: line.from.turn }] : []

export interface CardStep {
  readonly state: CardState
  readonly effects: readonly CardEffect[]
}

export function cardNext(before: CardState, event: CardEvent, now: number): CardStep {
  const { state, effects } = changed(before, event, now)
  const isNew =
    event.kind === "said" ||
    state.begun !== before.begun ||
    cardKey(state) !== cardKey(before)
  if (!isNew) return { state, effects }
  const { kept, line } = state
  const isShown = kept && !line && kept.picked === undefined
  return {
    state: {
      ...state,
      number: before.number + 1,
      isAttended: false,
      kept: isShown ? { ...kept, leavesAt: now + QUESTION_MS } : kept,
    },
    effects,
  }
}

function changed(state: CardState, event: CardEvent, now: number): CardStep {
  const after = (ms: number) => (ms === Infinity ? null : now + ms)
  const { kept, line } = state
  const only = (next: Partial<CardState>, effects: CardEffect[] = []): CardStep => ({
    state: { ...state, ...next },
    effects,
  })
  const until = (ms: number) => (state.isAttended ? null : after(ms))
  const replying = (turn: string) =>
    line?.reply && line.from.turn === turn ? line : null
  const replied = (said: Said, reply: CardReply, text: string): CardStep => {
    const sending: CardReply = { ...reply, phase: "sending", isFailed: false }
    return only({ line: { ...said, reply: sending, leavesAt: null } }, [
      { do: "reply", text, from: said.from },
    ])
  }
  switch (event.kind) {
    case "said": {
      const { reply, ...given } = event.line
      const { at, text, drawing } = given
      const [first, ...later] = drawing?.steps ?? []
      const said: Said = {
        ...given,
        ...(reply
          ? {
              reply: {
                isTried: reply.tried === true,
                phase: "waiting",
                isFailed: false,
              },
            }
          : {}),
        ...(drawing
          ? { drawing: { ...drawing, steps: [{ ...first, text }, ...later] } }
          : {}),
        from: event.from,
        step: 0,
        leavesAt: null,
      }
      return only(
        {
          line: { ...said, leavesAt: after(stays(said)) },
          pointed: at ? { turn: event.from.turn, at } : state.pointed,
        },
        dropped(line),
      )
    }
    case "wrote": {
      const { id, from, isOver } = event
      const isFirst = !state.begun.includes(id)
      const now = line?.written?.id === id ? line : null
      if (!isFirst && !now) return only({})
      const isMoved = now?.written?.isMoved === true
      const { at, marks, ...rest } = event.line
      const { choices } = rest
      const pointing = isMoved ? {} : { at, marks }
      const asking: CardReply = { isTried: false, phase: "waiting", isFailed: false }
      const said: Said = {
        ...rest,
        ...pointing,
        reply: choices?.length ? (now?.reply ?? asking) : undefined,
        picked: now?.picked,
        written: { id, isOver, isMoved },
        from,
        step: 0,
        leavesAt: null,
      }
      return only(
        {
          ...(isFirst ? { begun: [...state.begun, id].slice(-REMEMBERED) } : {}),
          line: { ...said, leavesAt: (isFirst ? after : until)(stays(said)) },
          pointed: pointing.at ? { turn: from.turn, at: pointing.at } : state.pointed,
        },
        isFirst ? dropped(line) : [],
      )
    }
    case "ended": {
      const { from, askId, isTaken = false } = event
      const asked = replying(from.turn)
      const isClick = line?.click && line.from.turn === from.turn
      if (asked?.reply && asked.reply.phase !== "waiting") return only({})
      const isAsked = askId !== undefined && !state.gone.includes(askId)
      const isCut = line?.written?.isOver === false && line.from.turn === from.turn
      if (asked?.reply && !isCut && !isAsked && !isTaken) {
        const reply: CardReply = { ...asked.reply, phase: "open" }
        return only({ line: { ...asked, reply, leavesAt: until(REPLY_MS) } })
      }
      const plain = asked && { ...asked, reply: undefined, choices: undefined }
      const left =
        isCut || isClick
          ? { line: null }
          : plain
            ? { line: { ...plain, leavesAt: until(staysFor(plain)) } }
            : {}
      if (!isAsked) return only(left, [{ do: "let-go", turn: from.turn }])
      const at = state.pointed?.turn === from.turn ? state.pointed.at : undefined
      const leavesAt = now + QUESTION_MS
      return only(
        { ...left, kept: { ...from, askId, at, isFailed: false, leavesAt } },
        letGo(kept),
      )
    }
    case "asks": {
      const left = state.asks
        .map(({ askId }) => askId)
        .filter((askId) => !event.asks.some((ask) => ask.askId === askId))
      const next = { asks: event.asks, gone: [...state.gone, ...left].slice(-REMEMBERED) }
      return kept && left.includes(kept.askId)
        ? only({ ...next, kept: null }, letGo(kept))
        : only(next)
    }
    case "closed":
      if (event.number !== state.number) return only({})
      return line
        ? only({ line: null }, dropped(line))
        : only({ kept: null }, letGo(kept))
    case "picked": {
      const shown = shownCard(state)
      if (line?.choices) {
        const isThere = line.choices.some(({ label }) => label === event.label)
        if (event.number !== state.number || !isThere || line.reply?.phase !== "open")
          return only({})
        return replied({ ...line, picked: event.label }, line.reply, event.label)
      }
      if (
        shown?.kind !== "question" ||
        !kept ||
        event.number !== state.number ||
        kept.picked !== undefined ||
        !shown.ask.choices.some(({ label }) => label === event.label)
      )
        return only({})
      const { askId, turn, near } = kept
      return only({ kept: { ...kept, picked: event.label, isFailed: false } }, [
        { do: "answer", askId, label: event.label, from: { turn, near } },
      ])
    }
    case "stepped": {
      if (event.number !== state.number || !line?.drawing || isAsking(line))
        return only({})
      const { length } = line.drawing.steps
      const step =
        event.to === "next" ? (line.step + 1) % length : Math.max(0, line.step - 1)
      return only({ line: { ...line, step, leavesAt: until(staysFor(line)) } })
    }
    case "guessed": {
      if (event.number !== state.number || !line?.drawing?.guess || !isAsking(line))
        return only({})
      const { drawing } = line
      const text = toldAbout(event.at, line.drawing.guess)
      const steps = drawing.steps.map((step, at) => (at === 1 ? { ...step, text } : step))
      return only({
        line: {
          ...line,
          drawing: { ...drawing, steps },
          guess: event.at,
          step: 1,
          leavesAt: until(staysFor(line)),
        },
      })
    }
    case "movedOn":
      if (event.number !== state.number || line?.click) return only({})
      if (line)
        return only({
          line: {
            ...line,
            marks: undefined,
            at: undefined,
            written: line.written && { ...line.written, isMoved: true },
          },
          pointed: state.pointed?.turn === line.from.turn ? null : state.pointed,
        })
      return only({ kept: kept && { ...kept, at: undefined } })
    case "looked":
      return only({ pointed: state.pointed?.turn === event.turn ? null : state.pointed })
    case "replied": {
      const text = event.text.trim()
      if (
        event.number !== state.number ||
        line?.reply?.phase !== "open" ||
        text === "" ||
        [...text].length > LONGEST_REPLY
      )
        return only({})
      return replied(line, line.reply, text)
    }
    case "reply-over":
      return replying(event.turn) ? only({ line: null }) : only({})
    case "click-over":
      return line?.click?.click === event.click ? only({ line: null }) : only({})
    case "reply-not-sent": {
      const asked = replying(event.turn)
      if (!asked?.reply) return only({}, [{ do: "let-go", turn: event.turn }])
      const reply: CardReply = { ...asked.reply, phase: "open", isFailed: true }
      return only({
        line: { ...asked, picked: undefined, reply, leavesAt: until(REPLY_MS) },
      })
    }
    case "spoken": {
      const asked = replying(event.turn)
      return asked && asked.reply?.phase !== "sending"
        ? only({ line: null }, dropped(asked))
        : only({})
    }
    case "sent":
      return kept?.askId === event.askId ? only({ kept: null }) : only({})
    case "not-sent":
      return kept?.askId === event.askId
        ? only({
            kept: {
              ...kept,
              picked: undefined,
              isFailed: true,
              leavesAt: until(QUESTION_MS),
            },
          })
        : only({}, [{ do: "let-go", turn: event.turn }])
    case "attended": {
      const { isAttended } = event
      if (event.number !== state.number || isAttended === state.isAttended)
        return only({})
      const from = (ms: number) => (isAttended ? null : after(ms))
      if (line)
        return only({ isAttended, line: { ...line, leavesAt: from(stays(line)) } })
      return kept
        ? only({ isAttended, kept: { ...kept, leavesAt: from(QUESTION_MS) } })
        : only({})
    }
    case "time": {
      const leavesAt = leaves(state)
      if (leavesAt === null || leavesAt > now) return only({})
      return line
        ? only({ line: null }, dropped(line))
        : only({ kept: null }, letGo(kept))
    }
    case "new-ask":
      return only({ line: null, kept: null }, [...dropped(line), ...letGo(kept)])
    case "lost":
      return only({
        kept: null,
        ...(line?.reply || line?.click || line?.written?.isOver === false
          ? { line: null }
          : {}),
      })
  }
}
