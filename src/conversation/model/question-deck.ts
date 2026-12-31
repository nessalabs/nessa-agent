import { questionAnswerReady, questionChoices, questionFieldReady } from "./questions"
import type { Conversation } from "./types"

type Remote = NonNullable<Conversation["remote"]>
export type AskedQuestion = Remote["questions"][number]
export type AskedField = AskedQuestion["questions"][number]

export interface Given {
  readonly values: readonly string[]
  readonly ownWords?: string
}

export interface QuestionDeck {
  readonly at: number
  readonly given: ReadonlyMap<string, Given | null>
  readonly step: "next" | "back"
}

export type DeckEvent =
  | { readonly kind: "pick"; readonly value: string }
  | { readonly kind: "words"; readonly words: string }
  | { readonly kind: "skip" }
  | { readonly kind: "wordsBack" }
  | { readonly kind: "move"; readonly by: number }
  | { readonly kind: "enter"; readonly focused?: string }

export type DeckAnswer = ReturnType<typeof questionChoices<AskedField>> | null

export interface DeckTurn {
  readonly deck: QuestionDeck
  readonly answer?: DeckAnswer
  readonly displaced?: string
}

export const freshDeck: QuestionDeck = { at: 0, given: new Map(), step: "next" }

const blank: Given = { values: [] }

export function deckField(
  deck: QuestionDeck,
  fields: readonly AskedField[],
): AskedField | undefined {
  return fields[deck.at]
}

export function givenTo(deck: QuestionDeck, field: AskedField): Given {
  return deck.given.get(field.key) ?? blank
}

export function fieldSettled(deck: QuestionDeck, field: AskedField): boolean {
  const given = deck.given.get(field.key)
  if (given === null) return true
  if (given === undefined) return false
  return (
    questionFieldReady(field, given.values) &&
    (given.values.length > 0 || given.ownWords !== undefined)
  )
}

export function deckDone(deck: QuestionDeck, fields: readonly AskedField[]): boolean {
  return fields.every((field) => fieldSettled(deck, field))
}

export function deckWords(deck: QuestionDeck): readonly string[] {
  return [...deck.given.values()].flatMap((given) => given?.ownWords ?? [])
}

function put(deck: QuestionDeck, field: AskedField, given: Given | null): QuestionDeck {
  const kept = new Map(deck.given)
  if (given !== null && given.values.length === 0 && given.ownWords === undefined)
    kept.delete(field.key)
  else kept.set(field.key, given)
  return { ...deck, given: kept }
}

function onward(deck: QuestionDeck, fields: readonly AskedField[]): QuestionDeck {
  const open = (field: AskedField) => !fieldSettled(deck, field)
  const later = fields.findIndex((field, index) => index > deck.at && open(field))
  const at = later >= 0 ? later : fields.findIndex(open)
  return at < 0 || at === deck.at
    ? deck
    : { ...deck, at, step: at > deck.at ? "next" : "back" }
}

function wholeAnswer(deck: QuestionDeck, fields: readonly AskedField[]): DeckAnswer {
  const chosen = new Map(fields.map((field) => [field.key, givenTo(deck, field).values]))
  const words = new Map(
    fields.map((field) => [field.key, givenTo(deck, field).ownWords ?? ""]),
  )
  return questionAnswerReady(fields, chosen, words)
    ? questionChoices(fields, chosen, words)
    : null
}

function settle(deck: QuestionDeck, fields: readonly AskedField[]): DeckTurn {
  return fields.length === 1 && deckDone(deck, fields)
    ? { deck, answer: wholeAnswer(deck, fields) }
    : { deck: onward(deck, fields) }
}

function pick(deck: QuestionDeck, field: AskedField, value: string): QuestionDeck {
  const { values, ownWords } = givenTo(deck, field)
  if (!field.multiSelect)
    return put(deck, field, {
      values: [value],
      ...(field.required && ownWords !== undefined ? { ownWords } : {}),
    })
  return put(deck, field, {
    values: values.includes(value)
      ? values.filter((each) => each !== value)
      : [...values, value],
    ...(ownWords === undefined ? {} : { ownWords }),
  })
}

export function deckAfter(
  deck: QuestionDeck,
  fields: readonly AskedField[],
  event: DeckEvent,
): DeckTurn {
  const field = deckField(deck, fields)
  const turned = turnedBy(deck, fields, event)
  if (!field || turned.answer === null || event.kind === "words") return turned
  const before = givenTo(deck, field).ownWords
  return before === undefined || givenTo(turned.deck, field).ownWords !== undefined
    ? turned
    : { ...turned, displaced: before }
}

function turnedBy(
  deck: QuestionDeck,
  fields: readonly AskedField[],
  event: DeckEvent,
): DeckTurn {
  const field = deckField(deck, fields)
  if (!field) return { deck }
  const { values } = givenTo(deck, field)
  switch (event.kind) {
    case "pick": {
      if (!field.options.some((option) => option.value === event.value)) return { deck }
      const picked = pick(deck, field, event.value)
      return field.multiSelect ? { deck: picked } : settle(picked, fields)
    }
    case "words": {
      const ownWords = event.words.trim()
      if (!field.freeText || !ownWords) return { deck }
      const kept = field.multiSelect || field.required ? values : []
      return settle(put(deck, field, { values: kept, ownWords }), fields)
    }
    case "skip":
      return field.required
        ? { deck, answer: null }
        : settle(put(deck, field, null), fields)
    case "wordsBack":
      return { deck: put(deck, field, { values }) }
    case "move": {
      const at = Math.max(0, Math.min(fields.length - 1, deck.at + event.by))
      return { deck: { ...deck, at, step: event.by < 0 ? "back" : "next" } }
    }
    case "enter": {
      const { focused } = event
      const picks =
        focused !== undefined &&
        (field.multiSelect ? values.length === 0 : !values.includes(focused))
      if (picks) {
        const picked = turnedBy(deck, fields, { kind: "pick", value: focused })
        return field.multiSelect && fieldSettled(picked.deck, field)
          ? turnedBy(picked.deck, fields, { kind: "enter" })
          : picked
      }
      if (deckDone(deck, fields)) return { deck, answer: wholeAnswer(deck, fields) }
      return fieldSettled(deck, field) ? { deck: onward(deck, fields) } : { deck }
    }
  }
}

export interface QuestionDesk {
  readonly front?: string
  readonly settled: boolean
  readonly decks: ReadonlyMap<string, QuestionDeck>
}

export const emptyQuestionDesk: QuestionDesk = { settled: false, decks: new Map() }

export function questionDeskListing(
  desk: QuestionDesk,
  listed: readonly string[],
): QuestionDesk {
  if (desk.front !== undefined && listed.includes(desk.front)) return desk
  const front = listed[0]
  const { front: before, ...rest } = desk
  if (front === undefined)
    return before === undefined && !desk.settled ? desk : { ...rest, settled: false }
  return { ...rest, front, settled: false }
}

export function deskDeck(desk: QuestionDesk): QuestionDeck {
  return desk.front === undefined ? freshDeck : (desk.decks.get(desk.front) ?? freshDeck)
}

export function deskHolding(
  desk: QuestionDesk,
  key: string,
  deck: QuestionDeck | undefined,
): QuestionDesk {
  const decks = new Map(desk.decks)
  if (deck === undefined) decks.delete(key)
  else decks.set(key, deck)
  const turned = key === desk.front && deck !== undefined && deck.at !== deskDeck(desk).at
  return { ...desk, decks, settled: desk.settled && !turned }
}
