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
  readonly turn: (event: DeckEvent) => void
  readonly editWords: () => void
  readonly say: (content: MessageContent) => "taken" | "held" | "message"
  readonly tryAgain: () => void
}

const askedKey = (serverId: string, questionSetId: string) =>
  `${serverId}:${questionSetId}`

const none: AskedQuestion[] = []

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
  const [flight, setFlight] = useState<{ key: string; sent: boolean }>()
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
      if (flight?.key === key && !flight.sent) continue
      const words = flight?.key === key ? [] : deckWords(deck)
      setHeld((now) => deskHolding(now, key, undefined))
      if (words.length > 0) dispatch(wordsKept({ id, words: words.join("\n\n") }))
    }
  })
  useEffect(() => keep(), [listed, remote?.questionsWaiting, flight])

  const key = desk.front
  useSettling(
    drawn ? key : undefined,
    (seen) => setHeld((now) => (now.front === seen ? { ...now, settled: true } : now)),
    () => setHeld((now) => (now.settled ? { ...now, settled: false } : now)),
  )

  const at = key === undefined ? -1 : listed.indexOf(key)
  const front = questions[at]
  const fields = front?.questions ?? []
  const deck = deskDeck(desk)
  const field = deckField(deck, fields)
  const pending =
    conversation.controlPending === true ||
    (flight !== undefined && !flight.sent && flight.key === key)
  const ready =
    front !== undefined && desk.settled && drawn && gatewayAvailable && !pending

  const answer = async (from: string, choices: DeckAnswer) => {
    if (!serverId) return
    const target = questionTargets({ sessionId: serverId, questions })[at]
    if (!target) return
    setFlight({ key: from, sent: false })
    const finished = await dispatch(
      controlConversation({ id, control: { kind: "answerQuestion", target, choices } }),
    )
    setFlight(
      controlConversation.rejected.match(finished)
        ? undefined
        : { key: from, sent: true },
    )
  }
  const turn = (event: DeckEvent) => {
    if (!ready || key === undefined) return
    const next = deckAfter(deck, fields, event)
    if (next.deck !== deck) setHeld((now) => deskHolding(now, key, next.deck))
    if (next.answer !== undefined) void answer(key, next.answer)
  }

  return {
    front,
    field,
    deck,
    done: deckDone(deck, fields),
    ...(front === undefined && waiting[0] ? { loading: waiting[0] } : {}),
    pending,
    ready,
    turn,
    editWords: () => {
      const words = field && deck.given.get(field.key)?.ownWords
      if (!ready || !words) return
      turn({ kind: "wordsBack" })
      dispatch(wordsKept({ id, words }))
    },
    say: (content) => {
      if (!drawn || !field) return "message"
      const words = contentText(content).trim()
      const alone = content.every(
        (part) => part.type === "text" || part.type === "pasted-text",
      )
      if (!alone || (words && !field.freeText)) return "message"
      if (!ready) return "held"
      turn(words ? { kind: "words", words } : { kind: "enter" })
      return words ? "taken" : "held"
    },
    tryAgain: () => void dispatch(refollowConversation(id)),
  }
}
