import { toldAbout, type Drawing, type Mark, type Spot } from "./drawing"

export type { Spot } from "./drawing"

export interface CardLine {
  readonly text: string
  readonly at?: Spot
  readonly copy?: string
  readonly marks?: readonly Mark[]
  readonly drawing?: Drawing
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

interface Said extends CardLine {
  readonly from: HeldTurn
  readonly step: number
  readonly guess?: number
  readonly leavesAt: number | null
}

export interface CardState {
  readonly number: number
  readonly line: Said | null
  readonly kept: Kept | null
  readonly asks: readonly CardAsk[]
  readonly gone: readonly string[]
  readonly pointed: { readonly turn: string; readonly at: Spot } | null
  readonly isUnderMouse: boolean
}

export type CardEvent =
  | { readonly kind: "said"; readonly from: HeldTurn; readonly line: CardLine }
  | { readonly kind: "ended"; readonly from: HeldTurn; readonly askId?: string }
  | { readonly kind: "asks"; readonly asks: readonly CardAsk[] }
  | { readonly kind: "closed"; readonly number: number }
  | { readonly kind: "picked"; readonly number: number; readonly label: string }
  | { readonly kind: "stepped"; readonly number: number; readonly to: "next" | "back" }
  | { readonly kind: "guessed"; readonly number: number; readonly at: number }
  | { readonly kind: "movedOn"; readonly number: number }
  | { readonly kind: "sent"; readonly askId: string }
  | { readonly kind: "not-sent"; readonly askId: string; readonly turn: string }
  | { readonly kind: "mouse"; readonly number: number; readonly isOver: boolean }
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

interface Shown {
  readonly number: number
  readonly turn: string
  readonly near: Spot
  readonly at?: Spot
}

export type CardShown =
  | (Shown &
      Omit<CardLine, "at"> & {
        readonly kind: "line"
        readonly step: number
        readonly guess?: number
      })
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
  asks: [],
  gone: [],
  pointed: null,
  isUnderMouse: false,
}

const LINE_MS = 4_000
const LETTER_MS = 60
const LONGEST_MS = 20_000
export const QUESTION_MS = 60_000
export const GUESS_MS = 60_000
const REMEMBERED = 8

export function staysFor({ text, copy, marks, drawing }: CardLine): number {
  if (copy !== undefined || marks || drawing) return LONGEST_MS
  return Math.min(LINE_MS + LETTER_MS * [...text].length, LONGEST_MS)
}

const isAsking = ({ drawing, guess }: Said): boolean =>
  drawing?.guess !== undefined && guess === undefined

const stays = (line: Said): number => (isAsking(line) ? GUESS_MS : staysFor(line))

export function shownCard({ number, line, kept, asks }: CardState): CardShown | null {
  if (line) {
    const { copy, at, from, marks, drawing, step, guess } = line
    const text = drawing?.steps[step]?.text ?? line.text
    return {
      kind: "line",
      number,
      ...from,
      text,
      copy,
      at,
      marks,
      drawing,
      step,
      guess,
    }
  }
  const ask = kept && asks.find(({ askId }) => askId === kept.askId)
  if (!ask) return null
  const { turn, near, at, picked, isFailed } = kept
  return { kind: "question", number, turn, near, at, ask, picked, isFailed }
}

const cardKey = (state: CardState): string | null =>
  state.line ? "line" : (shownCard(state) && state.kept?.askId) || null

export function leaves({ line, kept }: CardState): number | null {
  if (line) return line.leavesAt
  return kept && kept.picked === undefined ? kept.leavesAt : null
}

const letGo = (kept: Kept | null): CardEffect[] =>
  kept && kept.picked === undefined ? [{ do: "let-go", turn: kept.turn }] : []

export interface CardStep {
  readonly state: CardState
  readonly effects: readonly CardEffect[]
}

export function cardNext(before: CardState, event: CardEvent, now: number): CardStep {
  const { state, effects } = changed(before, event, now)
  const isNew = event.kind === "said" || cardKey(state) !== cardKey(before)
  if (!isNew) return { state, effects }
  const { kept, line } = state
  const isShown = kept && !line && kept.picked === undefined
  return {
    state: {
      ...state,
      number: before.number + 1,
      isUnderMouse: false,
      kept: isShown ? { ...kept, leavesAt: now + QUESTION_MS } : kept,
    },
    effects,
  }
}

function changed(state: CardState, event: CardEvent, now: number): CardStep {
  const { kept, line } = state
  const only = (next: Partial<CardState>, effects: CardEffect[] = []): CardStep => ({
    state: { ...state, ...next },
    effects,
  })
  switch (event.kind) {
    case "said": {
      const { at, text, drawing } = event.line
      const [first, ...later] = drawing?.steps ?? []
      const said: Said = {
        ...event.line,
        ...(drawing
          ? { drawing: { ...drawing, steps: [{ ...first, text }, ...later] } }
          : {}),
        from: event.from,
        step: 0,
        leavesAt: null,
      }
      return only({
        line: { ...said, leavesAt: now + stays(said) },
        pointed: at ? { turn: event.from.turn, at } : state.pointed,
      })
    }
    case "ended": {
      const { from, askId } = event
      if (askId === undefined || state.gone.includes(askId))
        return only({}, [{ do: "let-go", turn: from.turn }])
      const at = state.pointed?.turn === from.turn ? state.pointed.at : undefined
      const leavesAt = now + QUESTION_MS
      return only(
        { kept: { ...from, askId, at, isFailed: false, leavesAt } },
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
      return line ? only({ line: null }) : only({ kept: null }, letGo(kept))
    case "picked": {
      const shown = shownCard(state)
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
      const leavesAt = state.isUnderMouse ? null : now + staysFor(line)
      return only({ line: { ...line, step, leavesAt } })
    }
    case "guessed": {
      if (event.number !== state.number || !line?.drawing?.guess || !isAsking(line))
        return only({})
      const { drawing } = line
      const text = toldAbout(event.at, line.drawing.guess)
      const steps = drawing.steps.map((step, at) => (at === 1 ? { ...step, text } : step))
      const leavesAt = state.isUnderMouse ? null : now + staysFor(line)
      return only({
        line: {
          ...line,
          drawing: { ...drawing, steps },
          guess: event.at,
          step: 1,
          leavesAt,
        },
      })
    }
    case "movedOn":
      return event.number === state.number && line?.marks
        ? only({ line: { ...line, marks: undefined } })
        : only({})
    case "sent":
      return kept?.askId === event.askId ? only({ kept: null }) : only({})
    case "not-sent":
      return kept?.askId === event.askId
        ? only({
            kept: {
              ...kept,
              picked: undefined,
              isFailed: true,
              leavesAt: state.isUnderMouse ? null : now + QUESTION_MS,
            },
          })
        : only({}, [{ do: "let-go", turn: event.turn }])
    case "mouse": {
      const { isOver } = event
      if (event.number !== state.number || isOver === state.isUnderMouse) return only({})
      const until = (ms: number) => (isOver ? null : now + ms)
      if (line)
        return only({
          isUnderMouse: isOver,
          line: { ...line, leavesAt: until(stays(line)) },
        })
      return kept
        ? only({
            isUnderMouse: isOver,
            kept: { ...kept, leavesAt: until(QUESTION_MS) },
          })
        : only({})
    }
    case "time": {
      const leavesAt = leaves(state)
      if (leavesAt === null || leavesAt > now) return only({})
      return line ? only({ line: null }) : only({ kept: null }, letGo(kept))
    }
    case "new-ask":
      return only({ line: null, kept: null }, letGo(kept))
    case "lost":
      return only({ kept: null })
  }
}
