import { optionFacts, type WaitingDecision } from "./waiting-decisions"

export type ViewerDraft = { readonly choice: number } | { readonly own: string }

export type SendOutcomeWord = "sent" | "not-asked" | "failed" | "unknown"

export interface ViewerState {
  readonly front: string | undefined
  readonly place: number
  readonly moved: boolean
  readonly drafts: Readonly<Record<string, ViewerDraft>>
  readonly flights: Readonly<Record<string, string>>
  readonly messages: Readonly<Record<string, SentMessage>>
  readonly failures: Readonly<Record<string, SendOutcomeWord>>
  readonly decided: readonly string[]
  readonly unsure: readonly string[]
  readonly answered: number
}

export interface SentMessage {
  readonly id: string
  readonly text: string
}

export interface ViewerTarget {
  readonly sessionId?: string
  readonly askId?: string
}

export type ViewerEvent =
  | {
      readonly type: "open"
      readonly on: ViewerTarget | undefined
      readonly listed: readonly WaitingDecision[]
    }
  | {
      readonly type: "step"
      readonly by: 1 | -1
      readonly listed: readonly WaitingDecision[]
    }
  | { readonly type: "listed"; readonly listed: readonly WaitingDecision[] }
  | { readonly type: "draft"; readonly askId: string; readonly draft: ViewerDraft }
  | { readonly type: "undraft"; readonly askId: string }
  | { readonly type: "released"; readonly askId: string }
  | {
      readonly type: "refused"
      readonly askId: string
      readonly outcome: Exclude<SendOutcomeWord, "sent">
    }
  | {
      readonly type: "send"
      readonly sessionId: string
      readonly askId: string
      readonly message: SentMessage
      readonly listed: readonly WaitingDecision[]
    }
  | {
      readonly type: "settled"
      readonly sessionId: string
      readonly askId: string
      readonly outcome: SendOutcomeWord
      readonly listed: readonly WaitingDecision[]
    }

const unopened: ViewerState = {
  front: undefined,
  place: 0,
  moved: false,
  drafts: {},
  flights: {},
  messages: {},
  failures: {},
  decided: [],
  unsure: [],
  answered: 0,
}

export function openViewer(
  listed: readonly WaitingDecision[],
  on: ViewerTarget | undefined,
  kept: ViewerState = unopened,
): ViewerState {
  return viewerReducer(kept, { type: "open", on, listed })
}

function opened(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  on: ViewerTarget | undefined,
): ViewerState {
  const shown = shownOf(state, listed)
  const byAsk = shown.find(
    (each) => on?.askId !== undefined && each.ask.askId === on.askId,
  )
  const found = shown.findIndex(
    (each) => each.sessionId === (byAsk?.sessionId ?? on?.sessionId),
  )
  const place = Math.max(0, found)
  return { ...state, front: shown[place]?.sessionId, place, moved: false }
}

export function shownOf(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): readonly WaitingDecision[] {
  if (state.decided.length === 0) return listed
  const decided = new Set(state.decided)
  return listed.filter((each) => !decided.has(each.ask.askId))
}

export function frontIndex(
  state: ViewerState,
  shown: readonly WaitingDecision[],
): number {
  if (shown.length === 0) return -1
  const found = shown.findIndex((each) => each.sessionId === state.front)
  return found >= 0 ? found : Math.min(state.place, shown.length - 1)
}

export function inFront(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): { readonly shown: readonly WaitingDecision[]; readonly index: number } {
  const shown = shownOf(state, listed)
  return { shown, index: frontIndex(state, shown) }
}

export function canSend(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  sessionId: string,
  askId: string,
): boolean {
  return (
    entryOf(state.flights, sessionId) === undefined &&
    !state.decided.includes(askId) &&
    !state.unsure.includes(askId) &&
    listed.some((each) => each.sessionId === sessionId && each.ask.askId === askId)
  )
}

function pinned(state: ViewerState, listed: readonly WaitingDecision[]): ViewerState {
  const shown = shownOf(state, listed)
  const index = frontIndex(state, shown)
  const front = index >= 0 ? shown[index]?.sessionId : undefined
  return front === state.front && index === state.place
    ? state
    : { ...state, front, place: Math.max(0, index) }
}

function heldWhileListed(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): ViewerState {
  if (state.decided.length === 0) return state
  const asked = new Set(listed.map((each) => each.ask.askId))
  const decided = state.decided.filter((askId) => asked.has(askId))
  return decided.length === state.decided.length ? state : { ...state, decided }
}

export function entryOf<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): T | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined
}

function without<T>(record: Readonly<Record<string, T>>, key: string) {
  if (!Object.hasOwn(record, key)) return record
  const { [key]: _, ...rest } = record
  return rest
}

export function viewerReducer(state: ViewerState, event: ViewerEvent): ViewerState {
  switch (event.type) {
    case "open":
      return opened(state, event.listed, event.on)
    case "listed":
      return pinned(heldWhileListed(state, event.listed), event.listed)
    case "released":
      return state.decided.includes(event.askId)
        ? { ...state, decided: state.decided.filter((each) => each !== event.askId) }
        : state
    case "undraft":
      return Object.values(state.flights).includes(event.askId)
        ? state
        : { ...state, drafts: without(state.drafts, event.askId) }
    case "refused":
      return entryOf(state.failures, event.askId) === event.outcome
        ? state
        : { ...state, failures: { ...state.failures, [event.askId]: event.outcome } }
    case "step": {
      const at = pinned(state, event.listed)
      const shown = shownOf(at, event.listed)
      const index = frontIndex(at, shown)
      const next = Math.min(Math.max(index + event.by, 0), shown.length - 1)
      if (index < 0 || next === index) return at
      return { ...at, front: shown[next]?.sessionId, place: next, moved: true }
    }
    case "draft":
      return Object.values(state.flights).includes(event.askId)
        ? state
        : { ...state, drafts: { ...state.drafts, [event.askId]: event.draft } }
    case "send":
      if (!canSend(state, event.listed, event.sessionId, event.askId)) return state
      return {
        ...state,
        flights: { ...state.flights, [event.sessionId]: event.askId },
        messages: { ...state.messages, [event.askId]: event.message },
        failures: without(state.failures, event.askId),
      }
    case "settled": {
      if (entryOf(state.flights, event.sessionId) !== event.askId) return state
      const at = pinned(state, event.listed)
      const shown = shownOf(at, event.listed)
      const index = frontIndex(at, shown)
      const onIt = index >= 0 && shown[index]?.ask.askId === event.askId
      const flights = without(at.flights, event.sessionId)
      if (event.outcome !== "sent")
        return {
          ...at,
          flights,
          failures: { ...at.failures, [event.askId]: event.outcome },
          unsure: event.outcome === "unknown" ? [...at.unsure, event.askId] : at.unsure,
        }
      const stillListed = event.listed.some((each) => each.ask.askId === event.askId)
      const decided = stillListed ? [...at.decided, event.askId] : at.decided
      const after = { ...at, flights, decided, answered: at.answered + 1 }
      if (!onIt) return pinned(after, event.listed)
      const left = shownOf(after, event.listed)
      const next = Math.min(index, left.length - 1)
      return {
        ...after,
        front: next >= 0 ? left[next]?.sessionId : undefined,
        place: Math.max(0, next),
        moved: true,
      }
    }
  }
}

export function fitsInline(ask: WaitingDecision["ask"]): boolean {
  const bytes = new TextEncoder()
  const facts = optionFacts(ask)
  return (
    ask.choices.length <= 4 &&
    facts.length === 1 &&
    ask.choices.every(
      (choice) =>
        bytes.encode(choice.label).length <= 40 &&
        bytes.encode(choice.consequence).length <= 120,
    )
  )
}
