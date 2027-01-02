import {
  deckAfter,
  deckWords,
  freshDeck,
  type AskedQuestion,
  type DeckEvent,
  type Given,
  type QuestionDeck,
} from "../../../conversation/ask"
import { ownerQuestion } from "../../../conversation"
import {
  entryOf,
  locked,
  pagesOf,
  picksOf,
  shownOf,
  writtenIn,
  type ViewerDraft,
  type ViewerEvent,
  type ViewerState,
} from "./decisions-viewer"
import {
  answerText,
  toPick,
  type QuestionPage,
  type WaitingDecision,
} from "./waiting-decisions"

export interface ChatAsk {
  readonly item: string
  readonly parts: readonly WaitingDecision[]
  readonly question: AskedQuestion
}

export type ChatAnswer =
  | { readonly kind: "message"; readonly text: string; readonly choice?: number }
  | { readonly kind: "folder"; readonly choice: number }
  | { readonly kind: "choices" }
  | { readonly kind: "declined" }

export interface ChatAskTurn {
  readonly at: number
  readonly step: QuestionDeck["step"]
  readonly events: readonly ViewerEvent[]
  readonly answer?: ChatAnswer
  readonly displaced?: string
}

export interface Place {
  readonly at: number
  readonly step: QuestionDeck["step"]
}

export function chatAsks(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  sessionId: string,
): readonly ChatAsk[] {
  const items = new Map<string, WaitingDecision[]>()
  for (const each of shownOf(state, listed)) {
    if (each.sessionId !== sessionId) continue
    const parts = items.get(each.item)
    if (parts) parts.push(each)
    else items.set(each.item, [each])
  }
  return [...items].flatMap(([item, parts]) => {
    const first = parts[0]
    return first ? [{ item, parts, question: questionOf(item, first, parts) }] : []
  })
}

function questionOf(
  item: string,
  first: WaitingDecision,
  parts: readonly WaitingDecision[],
): AskedQuestion {
  if (!first.page) return ownerQuestion(first.ask, "Opens a list of folders.")
  return {
    questionSetId: item,
    turnId: first.page.executionId,
    questionId: first.page.questionId,
    message: first.page.message,
    questions: pagesOf(parts, item).map(({ page }) => askedField(page)),
  }
}

function askedField({ field }: QuestionPage): AskedQuestion["questions"][number] {
  return { ...field, options: field.options.map((option) => ({ ...option })) }
}

export function pagePick(
  page: QuestionPage,
  draft: ViewerDraft | undefined,
  index: number,
): { readonly draft: ViewerDraft; readonly displaced?: string } {
  const field = askedField(page)
  const values = picksOf(draft).flatMap((at) => field.options[at]?.value ?? [])
  const ownWords = writtenIn(draft)
  const before = { values, ...(ownWords ? { ownWords } : {}) }
  const { deck, displaced } = deckAfter(
    { ...freshDeck, given: new Map([[field.key, before]]) },
    [field],
    { kind: "pick", value: field.options[index]?.value ?? "" },
  )
  const given = deck.given.get(field.key)
  return {
    draft: given ? draftOf(field, given) : { picks: [] },
    ...(displaced === undefined ? {} : { displaced }),
  }
}

function draftFor(state: ViewerState, askId: string): ViewerDraft | undefined {
  return entryOf(state.locks, askId)?.draft ?? entryOf(state.drafts, askId)
}

function givenBy(
  ask: ChatAsk,
  part: number,
  draft: ViewerDraft | undefined,
): Given | null | undefined {
  if (!draft) return undefined
  if ("none" in draft) return null
  if ("own" in draft) {
    const ownWords = draft.own.trim()
    return ownWords && !draft.rethink ? { values: [], ownWords } : undefined
  }
  const options = ask.question.questions[part]?.options ?? []
  const values = picksOf(draft).flatMap((at) => options[at]?.value ?? [])
  const ownWords = draft.note?.trim()
  return values.length > 0 ? { values, ...(ownWords ? { ownWords } : {}) } : undefined
}

function draftOf(
  field: AskedQuestion["questions"][number] | undefined,
  given: Given | null,
): ViewerDraft {
  if (given === null) return { none: true }
  const { values, ownWords } = given
  const picks = values.flatMap((value) => {
    const at = field?.options.findIndex((option) => option.value === value) ?? -1
    return at < 0 ? [] : [at]
  })
  const [choice] = picks
  if (choice === undefined) return { own: ownWords ?? "" }
  const note = ownWords ? { note: ownWords } : {}
  return field?.multiSelect
    ? { picks: picks.sort((a, b) => a - b), ...note }
    : { choice, ...note }
}

export function deckOf(state: ViewerState, ask: ChatAsk, place: Place): QuestionDeck {
  const given = new Map<string, Given | null>()
  ask.parts.forEach((each, part) => {
    const field = ask.question.questions[part]
    const held = givenBy(ask, part, draftFor(state, each.ask.askId))
    if (field && held !== undefined) given.set(field.key, held)
  })
  return { ...freshDeck, ...place, given }
}

export function firstPlace(state: ViewerState, ask: ChatAsk): Place {
  const open = ask.parts.findIndex((each) => !locked(state, each))
  return { at: Math.max(0, open), step: "next" }
}

export function chatAskAfter(
  state: ViewerState,
  listed: readonly WaitingDecision[],
  ask: ChatAsk,
  place: Place,
  event: DeckEvent,
): ChatAskTurn {
  const before = deckOf(state, ask, place)
  const turned = deckAfter(before, ask.question.questions, event)
  const { deck, answer } = turned
  const left = deckWords(deck)
  const displaced =
    answer === null
      ? deckWords(before)
          .filter((words) => !left.includes(words))
          .join("\n\n") || undefined
      : turned.displaced
  const isLeaving = event.kind !== "move" && deck.at !== place.at
  const events = ask.parts.flatMap((each, part): readonly ViewerEvent[] => {
    const key = ask.question.questions[part]?.key ?? ""
    const askId = each.ask.askId
    const given = deck.given.get(key)
    const isChanged = given !== before.given.get(key)
    const wasLocked = locked(state, each)
    const locks =
      each.page !== undefined &&
      given !== undefined &&
      (answer !== undefined ? answer !== null : isLeaving && part === place.at)
    return [
      ...(isChanged && wasLocked ? [{ type: "unlock" as const, askId, listed }] : []),
      ...(!isChanged
        ? []
        : given === undefined
          ? [{ type: "undraft" as const, askId }]
          : [
              {
                type: "draft" as const,
                askId,
                draft: draftOf(ask.question.questions[part], given),
              },
            ]),
      ...(locks && (isChanged || !wasLocked)
        ? [{ type: "lock" as const, askId, listed }]
        : []),
    ]
  })
  return {
    at: deck.at,
    step: deck.step,
    events,
    ...(answer === undefined ? {} : { answer: answerOf(ask, deck, answer === null) }),
    ...(displaced === undefined ? {} : { displaced }),
  }
}

function answerOf(ask: ChatAsk, deck: QuestionDeck, isDeclined: boolean): ChatAnswer {
  const [first] = ask.parts
  if (!first || first.page) return { kind: isDeclined ? "declined" : "choices" }
  const field = ask.question.questions[0]
  const draft = draftOf(field, deck.given.get(field?.key ?? "") ?? null)
  if ("own" in draft) return { kind: "message", text: draft.own }
  if (!("choice" in draft)) return { kind: "declined" }
  const unpicked = toPick(first.ask, draft)
  if (unpicked !== undefined) return { kind: "folder", choice: unpicked }
  const text = answerText(first.ask, draft)
  return text === undefined
    ? { kind: "declined" }
    : { kind: "message", text, choice: draft.choice }
}
