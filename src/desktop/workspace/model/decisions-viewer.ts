import { optionFacts, type QuestionPage, type WaitingDecision } from "./waiting-decisions"
import { questionChoicesReady, questionFieldReady } from "../../../conversation"
import type { QuestionChoice } from "./transcript"

export type ViewerDraft =
  | {
      readonly choice: number
      readonly note?: string
      readonly fromCall?: true
      readonly noting?: true
    }
  | { readonly picks: readonly number[]; readonly note?: string }
  | {
      readonly own: string
      readonly fromCall?: true
      readonly rethink?: true
    }
  | { readonly none: true }

export function picksOf(draft: ViewerDraft | undefined): readonly number[] {
  if (draft === undefined || "own" in draft || "none" in draft) return []
  return "picks" in draft ? draft.picks : [draft.choice]
}

export function notedChoice(draft: ViewerDraft | undefined, index: number): ViewerDraft {
  const note =
    draft && "choice" in draft && draft.choice === index ? draft.note : undefined
  return { choice: index, noting: true, ...(note ? { note } : {}) }
}

export function pagePick(
  field: QuestionPage["field"],
  draft: ViewerDraft | undefined,
  index: number,
): ViewerDraft {
  const words = writtenIn(draft)
  const note = words && (field.multiSelect || field.required) ? { note: words } : {}
  if (!field.multiSelect) return { choice: index, ...note }
  const before = picksOf(draft)
  const picks = before.includes(index)
    ? before.filter((at) => at !== index)
    : [...before, index].sort((a, b) => a - b)
  return picks.length === 0 && words ? { own: words } : { picks, ...note }
}

export function writtenIn(draft: ViewerDraft | undefined): string {
  if (!draft || "none" in draft || ("fromCall" in draft && draft.fromCall)) return ""
  if ("own" in draft) return draft.rethink ? "" : draft.own.trim()
  return draft.note?.trim() ?? ""
}

export function writtenOn(state: ViewerState, decision: WaitingDecision): string {
  const { askId } = decision.ask
  return writtenIn(entryOf(state.locks, askId)?.draft ?? entryOf(state.drafts, askId))
}

export function ownDraft(draft: ViewerDraft | undefined): ViewerDraft {
  if (draft && "picks" in draft) return { own: draft.note ?? "" }
  return { own: draft && "own" in draft && !draft.rethink ? draft.own : "" }
}

export function withoutField(draft: ViewerDraft | undefined): ViewerDraft | undefined {
  if (!draft || !("choice" in draft) || !draft.noting) return undefined
  return { choice: draft.choice, ...(draft.note ? { note: draft.note } : {}) }
}

export function typedInto(draft: ViewerDraft | undefined, words: string): ViewerDraft {
  if (draft && "choice" in draft && draft.noting)
    return { choice: draft.choice, noting: true, ...(words ? { note: words } : {}) }
  return draft && "own" in draft && draft.rethink
    ? { own: words, rethink: true }
    : { own: words }
}

export type SendOutcomeWord = "sent" | "not-asked" | "failed" | "unknown" | "unconfirmed"

export interface ViewerLock {
  readonly item: string
  readonly draft: ViewerDraft
}

export interface ViewerAnswered {
  readonly item: string
  readonly sessionId: string
  readonly agent: string
  readonly rows: readonly { readonly question: string; readonly answer: string }[]
  readonly sentBack?: true
  readonly against?: { readonly choice: number }
}

export interface ViewerHold {
  readonly sessionId: string
  readonly item: string
  readonly text: string
  readonly returning?: true
  readonly choice?: number
  readonly spoken?: true
  readonly voiceGrantId?: string
}

export interface ViewerState {
  readonly front: string | undefined
  readonly place: number
  readonly moved: boolean
  readonly drafts: Readonly<Record<string, ViewerDraft>>
  readonly locks: Readonly<Record<string, ViewerLock>>
  readonly flights: Readonly<Record<string, string>>
  readonly messages: Readonly<Record<string, SentMessage>>
  readonly failures: Readonly<Record<string, SendOutcomeWord>>
  readonly decided: readonly string[]
  readonly unsure: readonly string[]
  readonly skips: readonly string[]
  readonly going: Readonly<Record<string, ViewerAnswered>>
  readonly answered: readonly ViewerAnswered[]
  readonly held: ViewerHold | undefined
}

export interface SentMessage {
  readonly id: string
  readonly text: string
  readonly returning?: true
  readonly choice?: number
  readonly spoken?: true
  readonly voiceGrantId?: string
}

export interface ViewerTarget {
  readonly sessionId?: string
  readonly askId?: string
  readonly from?: "chat"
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
  | {
      readonly type: "go"
      readonly askId: string
      readonly listed: readonly WaitingDecision[]
    }
  | { readonly type: "listed"; readonly listed: readonly WaitingDecision[] }
  | { readonly type: "draft"; readonly askId: string; readonly draft: ViewerDraft }
  | { readonly type: "undraft"; readonly askId: string }
  | {
      readonly type: "hold"
      readonly sessionId: string
      readonly item: string
      readonly text: string
      readonly returning?: true
      readonly choice?: number
      readonly spoken?: true
      readonly voiceGrantId?: string
      readonly listed: readonly WaitingDecision[]
    }
  | { readonly type: "unhold"; readonly item: string }
  | { readonly type: "release"; readonly item: string }
  | {
      readonly type: "lock"
      readonly askId: string
      readonly listed: readonly WaitingDecision[]
    }
  | {
      readonly type: "unlock"
      readonly askId: string
      readonly listed: readonly WaitingDecision[]
    }
  | { readonly type: "dismissed"; readonly item: string }
  | {
      readonly type: "refused"
      readonly item: string
      readonly outcome: Exclude<SendOutcomeWord, "sent">
    }
  | {
      readonly type: "send"
      readonly sessionId: string
      readonly item: string
      readonly message?: SentMessage
      readonly listed: readonly WaitingDecision[]
      readonly skip?: true
    }
  | {
      readonly type: "settled"
      readonly sessionId: string
      readonly item: string
      readonly outcome: SendOutcomeWord | "awaiting-transcript"
      readonly listed: readonly WaitingDecision[]
    }
  | {
      readonly type: "retired"
      readonly sessionId: string
      readonly item: string
      readonly messageId: string
      readonly outcome: "sent" | "unconfirmed" | "unknown"
      readonly listed: readonly WaitingDecision[]
    }

const unopened: ViewerState = {
  front: undefined,
  place: 0,
  moved: false,
  drafts: {},
  locks: {},
  flights: {},
  messages: {},
  failures: {},
  decided: [],
  unsure: [],
  skips: [],
  going: {},
  answered: [],
  held: undefined,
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
  const byAsk = shown.findIndex(
    (each) => on?.askId !== undefined && each.ask.askId === on.askId,
  )
  const byItem = shown.findIndex(
    (each) => on?.askId !== undefined && each.item === on.askId && !locked(state, each),
  )
  const bySession = shown.findIndex(
    (each) => on?.sessionId !== undefined && each.sessionId === on.sessionId,
  )
  const found = [byAsk, byItem, bySession].find((index) => index >= 0) ?? 0
  return { ...state, front: shown[found]?.ask.askId, place: found, moved: false }
}

export function shownOf(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): readonly WaitingDecision[] {
  if (state.decided.length === 0) return listed
  const decided = new Set(state.decided)
  return listed.filter((each) => !decided.has(each.item))
}

export function frontIndex(
  state: ViewerState,
  shown: readonly WaitingDecision[],
): number {
  if (shown.length === 0) return -1
  const found = shown.findIndex((each) => each.ask.askId === state.front)
  return found >= 0 ? found : Math.min(state.place, shown.length - 1)
}

export function inFront(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): { readonly shown: readonly WaitingDecision[]; readonly index: number } {
  const shown = shownOf(state, listed)
  return { shown, index: frontIndex(state, shown) }
}

function going(state: ViewerState, item: string): boolean {
  return Object.values(state.flights).includes(item)
}

export function locked(state: ViewerState, decision: WaitingDecision): boolean {
  return decision.page !== undefined && Object.hasOwn(state.locks, decision.ask.askId)
}

export function pagesOf(
  listed: readonly WaitingDecision[],
  item: string,
): readonly (WaitingDecision & { readonly page: QuestionPage })[] {
  return listed.filter(
    (each): each is WaitingDecision & { readonly page: QuestionPage } =>
      each.item === item && each.page !== undefined,
  )
}

export function whole(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  item: string,
): boolean {
  return pagesOf(listed, item).every((each) => locked(state, each))
}

export function canSend(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  sessionId: string,
  item: string,
): boolean {
  return (
    canDecline(state, listed, sessionId, item) &&
    whole(state, listed, item) &&
    (pagesOf(listed, item).length === 0 || answerTakes(state, listed, item))
  )
}

export function canDecline(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  sessionId: string,
  item: string,
): boolean {
  return (
    entryOf(state.flights, sessionId) === undefined &&
    state.held?.sessionId !== sessionId &&
    !state.decided.includes(item) &&
    !state.unsure.includes(item) &&
    listed.some((each) => each.sessionId === sessionId && each.item === item)
  )
}

function changeable(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  askId: string,
): WaitingDecision | undefined {
  const page = listed.find((each) => each.ask.askId === askId && each.page !== undefined)
  if (!page || going(state, page.item) || state.decided.includes(page.item))
    return undefined
  return page
}

export function blankDraft(page: QuestionPage, draft: ViewerDraft | undefined): boolean {
  if (draft === undefined || "none" in draft) return true
  if ("own" in draft) return draft.own.trim() === ""
  if ("picks" in draft)
    return !draft.picks.some((at) => page.field.options[at] !== undefined)
  return page.field.options[draft.choice] === undefined
}

export function pageReady(page: QuestionPage, draft: ViewerDraft | undefined): boolean {
  if (blankDraft(page, draft)) return !page.field.required
  const choice = pageChoice(page, draft as ViewerDraft)
  if (!choice) return false
  if (choice.ownWords !== undefined && !page.field.freeText) return false
  return questionFieldReady(page.field, choice.values)
}

export function canLock(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  askId: string,
): boolean {
  const page = changeable(state, listed, askId)
  const draft = draftOf(state, askId)
  if (!page?.page || Object.hasOwn(state.locks, askId)) return false
  if (!pageReady(page.page, draft)) return false
  const after = {
    ...state,
    locks: {
      ...state.locks,
      [askId]: { item: page.item, draft: keptDraft(page.page, draft) },
    },
  }
  return !whole(after, listed, page.item) || answerTakes(after, listed, page.item)
}

function answerTakes(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  item: string,
): boolean {
  return questionChoicesReady(
    pagesOf(listed, item).map(({ page }) => page.field),
    questionAnswer(state, listed, item),
  )
}

function pageChoice(page: QuestionPage, draft: ViewerDraft): QuestionChoice | undefined {
  if ("none" in draft) return undefined
  if ("own" in draft)
    return { key: page.field.key, values: [], ownWords: draft.own.trim() }
  const at = "picks" in draft ? draft.picks : [draft.choice]
  const values = at.flatMap((index) => {
    const option = page.field.options[index]
    return option ? [option.value] : []
  })
  const ownWords = draft.note?.trim()
  return { key: page.field.key, values, ...(ownWords ? { ownWords } : {}) }
}

function keptDraft(page: QuestionPage, draft: ViewerDraft | undefined): ViewerDraft {
  return draft === undefined || blankDraft(page, draft) ? { none: true } : draft
}

export function questionAnswer(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  item: string,
): readonly QuestionChoice[] {
  return pagesOf(listed, item).flatMap(({ ask, page }) => {
    const draft = entryOf(state.locks, ask.askId)?.draft
    const choice = draft === undefined ? undefined : pageChoice(page, draft)
    return choice ? [choice] : []
  })
}

export function pickWords(decision: WaitingDecision, draft: ViewerDraft): string {
  if ("none" in draft) return "Left unanswered"
  if ("own" in draft) return draft.own.trim()
  const at = "picks" in draft ? draft.picks : [draft.choice]
  const labels = at.flatMap((index) => decision.ask.choices[index]?.label ?? [])
  const note = draft.note?.trim()
  return [...labels, ...(note ? [note] : [])].join(", ")
}

function answeredRows(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  sessionId: string,
  item: string,
): ViewerAnswered | undefined {
  const pages = pagesOf(listed, item)
  const first = listed.find((each) => each.sessionId === sessionId && each.item === item)
  if (!first) return undefined
  const rows = state.skips.includes(item)
    ? [{ question: first.page?.message ?? first.ask.question, answer: "Skipped" }]
    : pages.length > 0
      ? pages.map((each) => {
          const draft = entryOf(state.locks, each.ask.askId)?.draft
          return {
            question: each.ask.question,
            answer: draft ? pickWords(each, draft) : "",
          }
        })
      : [
          {
            question: first.ask.question,
            answer: entryOf(state.messages, item)?.text ?? "",
          },
        ]
  const message = entryOf(state.messages, item)
  const sentBack = message?.returning
  const picked =
    pages.length === 0 && !sentBack && !state.skips.includes(item)
      ? message?.choice
      : undefined
  const against =
    picked !== undefined &&
    first.ask.choices[first.ask.recommended] !== undefined &&
    picked !== first.ask.recommended
      ? { choice: picked }
      : undefined
  return {
    item,
    sessionId,
    agent: first.agent,
    rows,
    ...(sentBack ? { sentBack } : {}),
    ...(against ? { against } : {}),
  }
}

function pinned(state: ViewerState, listed: readonly WaitingDecision[]): ViewerState {
  const shown = shownOf(state, listed)
  const index = frontIndex(state, shown)
  const front = index >= 0 ? shown[index]?.ask.askId : undefined
  return front === state.front && index === state.place
    ? state
    : { ...state, front, place: Math.max(0, index) }
}

function heldWhileListed(
  state: ViewerState,
  listed: readonly WaitingDecision[],
): ViewerState {
  const items = new Set(listed.map((each) => each.item))
  const decided = state.decided.filter((item) => items.has(item))
  const kept = Object.entries(state.locks).filter(
    ([, lock]) => items.has(lock.item) || going(state, lock.item),
  )
  const locksChanged = kept.length !== Object.keys(state.locks).length
  if (decided.length === state.decided.length && !locksChanged) return state
  return {
    ...state,
    decided: decided.length === state.decided.length ? state.decided : decided,
    locks: locksChanged ? Object.fromEntries(kept) : state.locks,
  }
}

export function entryOf<T>(
  record: Readonly<Record<string, T>>,
  key: string,
): T | undefined {
  return Object.hasOwn(record, key) ? record[key] : undefined
}

export function pendingAnswer(
  state: ViewerState,
  sessionId: string,
  item: string,
  messageId: string,
): SentMessage | undefined {
  const message = entryOf(state.messages, item)
  return message?.id === messageId && entryOf(state.going, item)?.sessionId === sessionId
    ? message
    : undefined
}

function without<T>(record: Readonly<Record<string, T>>, key: string) {
  if (!Object.hasOwn(record, key)) return record
  const { [key]: _, ...rest } = record
  return rest
}

function onward(state: ViewerState, listed: readonly WaitingDecision[]): ViewerState {
  const shown = shownOf(state, listed)
  const index = frontIndex(state, shown)
  if (index < 0) return state
  const open = (each: WaitingDecision) => !locked(state, each)
  const after = shown.findIndex((each, at) => at > index && open(each))
  const next = after >= 0 ? after : shown.findIndex(open)
  if (next < 0 || next === index) return state
  return { ...state, front: shown[next]?.ask.askId, place: next, moved: true }
}

function draftOf(state: ViewerState, askId: string): ViewerDraft | undefined {
  return entryOf(state.drafts, askId)
}

export function viewerReducer(state: ViewerState, event: ViewerEvent): ViewerState {
  switch (event.type) {
    case "open":
      return opened(state, event.listed, event.on)
    case "listed":
      return pinned(heldWhileListed(state, event.listed), event.listed)
    case "undraft":
      return going(state, itemOfDraft(state, event.askId))
        ? state
        : { ...state, drafts: without(state.drafts, event.askId) }
    case "dismissed":
      return state.unsure.includes(event.item)
        ? state
        : { ...state, failures: without(state.failures, event.item) }
    case "refused":
      return entryOf(state.failures, event.item) === event.outcome
        ? state
        : { ...state, failures: { ...state.failures, [event.item]: event.outcome } }
    case "step": {
      const at = pinned(state, event.listed)
      const shown = shownOf(at, event.listed)
      const index = frontIndex(at, shown)
      const next = Math.min(Math.max(index + event.by, 0), shown.length - 1)
      if (index < 0 || next === index) return at
      return { ...at, front: shown[next]?.ask.askId, place: next, moved: true }
    }
    case "go": {
      const shown = shownOf(state, event.listed)
      const next = shown.findIndex((each) => each.ask.askId === event.askId)
      if (next < 0 || shown[next]?.ask.askId === state.front) return state
      return { ...state, front: event.askId, place: next, moved: true }
    }
    case "hold": {
      const ask = event.listed.find(
        (each) => each.sessionId === event.sessionId && each.item === event.item,
      )
      if (
        state.held !== undefined ||
        !ask ||
        ask.page !== undefined ||
        event.text.trim() === "" ||
        !canSend(state, event.listed, event.sessionId, event.item)
      )
        return state
      return {
        ...state,
        held: {
          sessionId: event.sessionId,
          item: event.item,
          text: event.text,
          ...(event.returning ? { returning: true as const } : {}),
          ...(event.choice === undefined ? {} : { choice: event.choice }),
          ...(event.spoken ? { spoken: true as const } : {}),
          ...(event.voiceGrantId === undefined
            ? {}
            : { voiceGrantId: event.voiceGrantId }),
        },
      }
    }
    case "unhold":
    case "release":
      return state.held?.item === event.item ? { ...state, held: undefined } : state
    case "draft": {
      const page = Object.hasOwn(state.locks, event.askId)
      if (
        page ||
        going(state, itemOfDraft(state, event.askId)) ||
        state.held?.item === itemOfDraft(state, event.askId)
      )
        return state
      return { ...state, drafts: { ...state.drafts, [event.askId]: event.draft } }
    }
    case "lock": {
      const page = changeable(state, event.listed, event.askId)
      const draft = draftOf(state, event.askId)
      if (!page?.page || !canLock(state, event.listed, event.askId)) return state
      const locks = {
        ...state.locks,
        [event.askId]: { item: page.item, draft: keptDraft(page.page, draft) },
      }
      return onward(
        {
          ...pinned(state, event.listed),
          locks,
          drafts: without(state.drafts, event.askId),
        },
        event.listed,
      )
    }
    case "unlock": {
      const page = changeable(state, event.listed, event.askId)
      const lock = entryOf(state.locks, event.askId)
      if (!page || !lock) return state
      return {
        ...state,
        locks: without(state.locks, event.askId),
        drafts: { ...state.drafts, [event.askId]: lock.draft },
      }
    }
    case "send": {
      if (
        event.skip
          ? !canDecline(state, event.listed, event.sessionId, event.item) ||
            pagesOf(event.listed, event.item).length === 0
          : !canSend(state, event.listed, event.sessionId, event.item)
      )
        return state
      const skips = event.skip
        ? [...state.skips, event.item]
        : state.skips.filter((each) => each !== event.item)
      const messages = event.message
        ? { ...state.messages, [event.item]: event.message }
        : state.messages
      const record = answeredRows(
        { ...state, skips, messages },
        event.listed,
        event.sessionId,
        event.item,
      )
      return {
        ...state,
        skips,
        going: record ? { ...state.going, [event.item]: record } : state.going,
        flights: { ...state.flights, [event.sessionId]: event.item },
        messages,
        failures: without(state.failures, event.item),
      }
    }
    case "retired":
    case "settled": {
      if (event.type === "retired") {
        if (
          !pendingAnswer(state, event.sessionId, event.item, event.messageId) ||
          entryOf(state.flights, event.sessionId) === event.item
        )
          return state
      } else if (entryOf(state.flights, event.sessionId) !== event.item) return state
      const at = pinned(state, event.listed)
      const shown = shownOf(at, event.listed)
      const index = frontIndex(at, shown)
      const onIt = index >= 0 && shown[index]?.item === event.item
      const flights =
        event.type === "retired" ? at.flights : without(at.flights, event.sessionId)
      const going =
        event.outcome === "awaiting-transcript" ? at.going : without(at.going, event.item)
      if (event.outcome !== "sent") {
        const outcome =
          event.outcome === "awaiting-transcript" ? "unknown" : event.outcome
        const block =
          outcome === "unknown" ||
          outcome === "unconfirmed" ||
          (outcome === "not-asked" && Object.hasOwn(at.messages, event.item))
        return heldWhileListed(
          {
            ...at,
            flights,
            going,
            failures: { ...at.failures, [event.item]: outcome },
            unsure:
              block && !at.unsure.includes(event.item)
                ? [...at.unsure, event.item]
                : at.unsure,
          },
          event.listed,
        )
      }
      const stillListed = event.listed.some((each) => each.item === event.item)
      const decided = stillListed ? [...at.decided, event.item] : at.decided
      const record = entryOf(at.going, event.item)
      const answered = record ? [...at.answered, record] : at.answered
      const after = heldWhileListed(
        {
          ...at,
          flights,
          decided,
          answered,
          going,
          failures: without(at.failures, event.item),
          unsure:
            event.type === "retired"
              ? at.unsure.filter((item) => item !== event.item)
              : at.unsure,
        },
        event.listed,
      )
      if (!onIt) return pinned(after, event.listed)
      const left = shownOf(after, event.listed)
      const next = Math.min(index, left.length - 1)
      return {
        ...after,
        front: next >= 0 ? left[next]?.ask.askId : undefined,
        place: Math.max(0, next),
        moved: true,
      }
    }
  }
}

function itemOfDraft(state: ViewerState, askId: string): string {
  return entryOf(state.locks, askId)?.item ?? askId
}

export function fitsInline(ask: WaitingDecision["ask"]): boolean {
  const bytes = new TextEncoder()
  const facts = optionFacts(ask)
  return (
    ask.choices.length <= 4 &&
    facts.length === 1 &&
    ask.choices.every(
      (choice) =>
        choice.picks === undefined &&
        bytes.encode(choice.label).length <= 40 &&
        bytes.encode(choice.consequence).length <= 120,
    )
  )
}
