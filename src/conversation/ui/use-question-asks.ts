import { questionTargets } from "@nessa/client/internal"
import { useEffect, useEffectEvent, useMemo, useState } from "react"
import { contentText, type Conversation, type MessageContent } from "../model"
import {
  deckAfter,
  deckDone,
  deckField,
  deckWords,
  deskDeck,
  deskHolding,
  emptyQuestionDesk,
  questionDeskListing,
  type AskedField,
  type AskedQuestion,
  type DeckAnswer,
  type DeckEvent,
  type QuestionDeck,
} from "../model/question-deck"
import {
  controlConversation,
  refollowConversation,
  wordsKept,
} from "../adapters/store/slice"
import { useConversationDispatch } from "../adapters/store/hooks"
import { optionNamed } from "../model/option-letter"
import { useSettling } from "./use-settling"

type Remote = NonNullable<Conversation["remote"]>

export type QuestionedConversation = Pick<
  Conversation,
  "id" | "serverConversationId" | "controlPending"
> & {
  readonly remote?: Pick<Remote, "questions" | "questionsWaiting"> | undefined
}

export interface QuestionAsks {
  readonly front?: AskedQuestion
  readonly field?: AskedField
  readonly deck: QuestionDeck
  readonly done: boolean
  readonly loading?: { readonly message: string; readonly failed: boolean }
  readonly pending: boolean
  readonly ready: boolean
  readonly skips: boolean
  readonly failure?: string
  readonly recommended?: string
  readonly turn: (event: DeckEvent) => void
  readonly editWords: () => void
  readonly takesWords: (content: MessageContent) => boolean
  readonly named: (content: MessageContent) => string | undefined
  readonly say: (
    content: MessageContent,
    taken: () => void,
  ) => "taken" | "held" | "message"
  readonly tryAgain: () => void
}

const askedKey = (serverId: string, questionSetId: string) =>
  `${serverId}:${questionSetId}`

const none: AskedQuestion[] = []

const alone = (content: MessageContent) =>
  content.every((part) => part.type === "text" || part.type === "pasted-text")

export function useQuestionAsks(
  conversation: QuestionedConversation,
  { gatewayAvailable, drawn }: { gatewayAvailable: boolean; drawn: boolean },
): QuestionAsks {
  const dispatch = useConversationDispatch()
  const { id, remote, serverConversationId: serverId } = conversation
  const questions = serverId ? (remote?.questions ?? none) : none
  const waiting = serverId ? (remote?.questionsWaiting ?? []) : []
  const listed = useMemo(
    () => questions.map((ask) => askedKey(serverId ?? "", ask.questionSetId)),
    [serverId, questions],
  )
  const [held, setHeld] = useState(emptyQuestionDesk)
  const [flights, setFlights] = useState<ReadonlyMap<string, "sending" | "sent">>(
    new Map(),
  )
  const flown = (key: string, state: "sending" | "sent" | undefined) =>
    setFlights((now) => {
      const next = new Map(now)
      if (state === undefined) next.delete(key)
      else next.set(key, state)
      return next
    })
  const desk = questionDeskListing(held, listed)
  if (desk !== held) setHeld(desk)

  const keep = useEffectEvent(() => {
    if (!serverId || !remote) return
    const alive = new Set([
      ...listed,
      ...waiting.map((one) => askedKey(serverId, one.questionSetId)),
    ])
    for (const [key, deck] of desk.decks) {
      if (!key.startsWith(`${serverId}:`) || alive.has(key)) continue
      const flight = flights.get(key)
      if (flight === "sending") continue
      const words = flight === "sent" ? [] : deckWords(deck)
      setHeld((now) => deskHolding(now, key, undefined))
      if (flight) flown(key, undefined)
      if (words.length > 0) dispatch(wordsKept({ id, words: words.join("\n\n") }))
    }
  })
  useEffect(() => keep(), [listed, remote?.questionsWaiting, flights])

  const key = desk.front
  const cardOf = (one: typeof desk) =>
    one.front === undefined ? undefined : `${one.front}:${deskDeck(one).at}`
  useSettling(
    drawn ? cardOf(desk) : undefined,
    (seen) => setHeld((now) => (cardOf(now) === seen ? { ...now, settled: true } : now)),
    () => setHeld((now) => (now.settled ? { ...now, settled: false } : now)),
  )

  const at = key === undefined ? -1 : listed.indexOf(key)
  const front = questions[at]
  const fields = front?.questions ?? []
  const deck = deskDeck(desk)
  const field = deckField(deck, fields)
  const pending =
    conversation.controlPending === true || (key !== undefined && flights.has(key))
  const ready =
    front !== undefined && desk.settled && drawn && gatewayAvailable && !pending

  const answer = async (from: string, choices: DeckAnswer, words: readonly string[]) => {
    if (!serverId) return
    const target = questionTargets({ sessionId: serverId, questions })[at]
    if (!target) return
    flown(from, "sending")
    const finished = await dispatch(
      controlConversation({ id, control: { kind: "answerQuestion", target, choices } }),
    )
    const refused = controlConversation.rejected.match(finished)
    flown(from, refused ? undefined : "sent")
    if (!refused && choices === null && words.length > 0)
      dispatch(wordsKept({ id, words: words.join("\n\n") }))
  }
  const turn = (event: DeckEvent) => {
    if (key === undefined || (event.kind === "move" ? pending : !ready)) return
    const next = deckAfter(deck, fields, event)
    if (next.deck !== deck) setHeld((now) => deskHolding(now, key, next.deck))
    if (next.displaced !== undefined) dispatch(wordsKept({ id, words: next.displaced }))
    if (next.answer !== undefined) void answer(key, next.answer, deckWords(next.deck))
  }

  const takesWords = (content: MessageContent) =>
    drawn && field?.freeText === true && alone(content)

  const named = (content: MessageContent) =>
    drawn && alone(content)
      ? optionNamed(field?.options ?? [], contentText(content))?.value
      : undefined

  return {
    front,
    field,
    deck,
    done: deckDone(deck, fields),
    ...(front === undefined && waiting[0] ? { loading: waiting[0] } : {}),
    pending,
    ready,
    skips: true,
    turn,
    editWords: () => {
      turn({ kind: "wordsBack" })
    },
    takesWords,
    named,
    say: (content, taken) => {
      const words = contentText(content).trim()
      const picked = named(content)
      if (
        words
          ? picked === undefined && !takesWords(content)
          : !field || !drawn || !alone(content)
      )
        return "message"
      if (!ready) return "held"
      if (words) taken()
      if (picked !== undefined) turn({ kind: "pick", value: picked })
      else turn(words ? { kind: "words", words } : { kind: "enter" })
      return words ? "taken" : "held"
    },
    tryAgain: () => void dispatch(refollowConversation(id)),
  }
}
