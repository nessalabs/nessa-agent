import { useMemo, useRef, useState } from "react"
import {
  ANSWER_HINT,
  AskCard,
  deckDone,
  deckField,
  emptyQuestionDesk,
  freshDeck,
  optionNamed,
  questionDeskListing,
  useSettling,
  type DeckEvent,
  type QuestionAsks,
  type QuestionDeck,
  type QuestionDesk,
} from "../../../../conversation"
import { withoutTheTellingLine } from "../../../secrets"
import { composerFieldSelector } from "../../../model/composer-field"
import type { ComposerAsk } from "../../../ui/composer"
import { retryReview } from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  selectAnswerableDecisions,
  selectComposerDraft,
  selectOutbox,
  selectSession,
  selectTranscript,
} from "../../adapters/store/selectors"
import {
  chatAskAfter,
  chatAsks,
  deckOf,
  firstPlace,
  type ChatAnswer,
  type ChatAsk,
} from "../../model/chat-ask"
import { canDecline, entryOf } from "../../model/decisions-viewer"
import { answerText, waitingDecisions } from "../../model/waiting-decisions"
import { AutoPickLine } from "../chrome/auto-pick"
import { AnswerStatus } from "../decisions/answer-status"
import {
  useDecisionAnswersIfAny,
  useWaitingAnswer,
  type DecisionAnswers,
} from "../decisions/decision-answers"
import { openDecisions } from "../decisions/decisions-opening"
import { useFolderAnswer } from "../decisions/folder-answer"
import "./chat-ask.css"

export interface ChatAskBox {
  readonly ask?: ComposerAsk & { readonly placeholder: string }
  readonly onPress: () => void
  readonly say: (words: string, isAlone: boolean) => "taken" | "held" | "message"
}

const quietDeck = { ...freshDeck }
const nothing = () => {}

function placeOf(desk: QuestionDesk, answers: DecisionAnswers, ask: ChatAsk) {
  return desk.decks.get(ask.item) ?? firstPlace(answers.viewer, ask)
}

export function useChatAsk(
  sessionId: string,
  text: string,
  onTextChange: (text: string) => void,
): ChatAskBox {
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const answers = useDecisionAnswersIfAny()
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const isAnswerable = useWorkspaceSelector((state) =>
    selectAnswerableDecisions(state).some((each) => each.sessionId === sessionId),
  )
  const listed = useMemo(
    () => (session && isAnswerable ? waitingDecisions([session]) : []),
    [session, isAnswerable],
  )
  const loading = useWorkspaceSelector((state) =>
    selectTranscript(state, sessionId)?.questions?.find((each) => each.loading),
  )
  const viewer = answers?.viewer
  const asks = useMemo(
    () => (viewer ? chatAsks(viewer, listed, sessionId) : []),
    [viewer, listed, sessionId],
  )
  const [held, setHeld] = useState(emptyQuestionDesk)
  const items = asks.map((each) => each.item)
  const desk = questionDeskListing(held, items)
  if (desk !== held) setHeld(desk)
  const ask = asks.find((each) => each.item === desk.front)
  const folder = useFolderAnswer((askId) => items.includes(askId))

  const place = answers && ask ? placeOf(desk, answers, ask) : quietDeck
  const shown = ask ? `${ask.item}:${place.at}` : undefined
  useSettling(
    shown,
    () => setHeld((now) => ({ ...now, settled: true })),
    () => setHeld((now) => (now.settled ? { ...now, settled: false } : now)),
  )

  const pressedFor = useRef<string>(undefined)
  const composer = useRef<Element>(null)
  const inComposer = (node: HTMLDivElement | null) => {
    if (node) composer.current = node.closest(".desktop-composer")
  }
  const focusField = () =>
    composer.current?.querySelector<HTMLElement>(composerFieldSelector)?.focus()
  const first = ask?.parts[0]
  const isQueued = useWaitingAnswer(first)
  const sentId = viewer && ask && entryOf(viewer.messages, ask.item)?.id
  const rowState = useWorkspaceSelector(
    (state) =>
      selectOutbox(state, sessionId).find((row) => row.id === sentId)?.delivery?.state,
  )
  const [failedInChat, setFailedInChat] = useState<string>()
  if (rowState === "failed" && failedInChat !== sentId) setFailedInChat(sentId)
  const isToldInChat =
    rowState === "waiting" ||
    (sentId !== undefined &&
      failedInChat === sentId &&
      entryOf(viewer?.failures ?? {}, ask?.item ?? "") !== "unconfirmed")
  const giveBack = (words: string) => {
    const now = selectComposerDraft(store.getState(), sessionId)?.text ?? ""
    onTextChange(now.trim() ? `${now}\n\n${words}` : words)
  }
  const onPress = () => {
    pressedFor.current = shown
  }
  const isPressedFor = () => pressedFor.current === shown
  const aside = (loadingCard?: ChatAskBox["ask"]): ChatAskBox => ({
    ...(loadingCard ? { ask: loadingCard } : {}),
    onPress,
    say: () => (isPressedFor() ? "message" : "held"),
  })
  if (!answers || !viewer) return aside()
  if (!ask || !first)
    return aside(
      !ask && loading
        ? {
            card: (
              <div ref={inComposer} className="chat-ask">
                <AskCard
                  asks={loadingAsks(loading.message, loading.loading === "failed", () => {
                    if (loading.key)
                      void dispatch(retryReview({ sessionId, approvalId: loading.key }))
                  })}
                  gatewayAvailable
                  onEnd={focusField}
                />
              </div>
            ),
            placeholder: "Reply…",
            onEnter: nothing,
          }
        : undefined,
    )

  const deck = deckOf(viewer, ask, place)
  const fields = ask.question.questions
  const field = deckField(deck, fields)
  const canAnswer = canDecline(viewer, listed, sessionId, ask.item)
  const isPending =
    entryOf(viewer.flights, sessionId) === ask.item || viewer.held?.item === ask.item
  const isReady = canAnswer && desk.settled
  const optionIn = (words: string) => optionNamed(field?.options ?? [], words)?.value
  const details = () =>
    openDecisions({
      sessionId,
      askId: ask.parts[place.at]?.ask.askId ?? ask.item,
      ...(first.page ? {} : { from: "chat" as const }),
    })

  const act = (answer: ChatAnswer) => {
    switch (answer.kind) {
      case "message":
        return void answers.send(
          first,
          answer.text,
          answer.choice === undefined ? {} : { choice: answer.choice },
        )
      case "choices":
        return void answers.answer(first)
      case "declined":
        return void answers.answer(first, true)
      case "folder": {
        const { choice } = answer
        if (!folder.ask) return details()
        return folder.ask({
          askId: first.ask.askId,
          sessionId,
          question: first.ask.question,
          onChosen: (note) => {
            const chosen = answerText(first.ask, { choice, note })
            if (chosen) void answers.send(first, chosen, { choice })
          },
        })
      }
    }
  }
  const turn = (event: DeckEvent) => {
    if (event.kind === "move" ? isPending : !isReady) return
    const next = chatAskAfter(
      answers.read(),
      selectAnswerableDecisions(store.getState()),
      ask,
      place,
      event,
    )
    for (const each of next.events) answers.change(each)
    setHeld((now) => ({
      ...now,
      decks: new Map(now.decks).set(ask.item, {
        ...freshDeck,
        at: next.at,
        step: next.step,
      }),
      settled: now.settled && next.at === place.at,
    }))
    if (next.displaced !== undefined) giveBack(next.displaced)
    if (next.answer) act(next.answer)
  }

  return {
    ask: {
      card: (
        <div
          ref={inComposer}
          className="chat-ask"
          data-chat-ask={ask.item}
          {...(first.page
            ? { "data-question": first.page.questionId }
            : { "data-owner-ask": first.ask.askId })}
        >
          <AskCard
            asks={{
              front: ask.question,
              ...(field ? { field } : {}),
              deck: withoutTellingLines(deck),
              done: deckDone(deck, fields),
              pending: isPending,
              ready: isReady,
              turn,
              editWords: () => turn({ kind: "wordsBack" }),
              takesWords: () => field?.freeText === true,
              skips: first.page !== undefined,
              ...(first.page
                ? {}
                : { recommended: first.ask.choices[first.ask.recommended]?.label }),
              named: () => optionIn(text),
              say: () => "held",
              tryAgain: nothing,
            }}
            named={optionIn(text)}
            corner={
              <button
                type="button"
                className="ask-card-skip"
                data-chat-ask-details=""
                {...(first.page
                  ? { "data-question-answer": "" }
                  : { "data-owner-ask-decide": "" })}
                onClick={details}
              >
                Details
              </button>
            }
            gatewayAvailable
            onEnd={focusField}
          />
          <div className="chat-ask-foot">
            {isToldInChat ? null : <AnswerStatus decision={first} />}
            {first.page ? null : (
              <AutoPickLine sessionId={sessionId} askId={first.ask.askId} />
            )}
          </div>
          {folder.surface}
        </div>
      ),
      placeholder:
        !canAnswer || !field
          ? "Reply…"
          : field.options.length === 0
            ? "Type your answer"
            : field.freeText
              ? ANSWER_HINT
              : "Type a letter, or a message",
      onEnter: () => turn({ kind: "enter" }),
    },
    onPress,
    say: (words, isAlone) => {
      if (!isPressedFor()) return "held"
      if (isPending && !isQueued) return "held"
      const value = optionIn(words)
      if (!canAnswer || !field || !isAlone || (value === undefined && !field.freeText))
        return "message"
      if (!isReady) return "held"
      onTextChange("")
      turn(value === undefined ? { kind: "words", words } : { kind: "pick", value })
      return "taken"
    },
  }
}

function withoutTellingLines(deck: QuestionDeck): QuestionDeck {
  const given = [...deck.given].map(
    ([key, each]) =>
      [
        key,
        each?.ownWords === undefined
          ? each
          : { ...each, ownWords: withoutTheTellingLine(each.ownWords).text },
      ] as const,
  )
  return { ...deck, given: new Map(given) }
}

function loadingAsks(
  message: string,
  isFailed: boolean,
  tryAgain: () => void,
): QuestionAsks {
  return {
    loading: { message, failed: isFailed },
    deck: freshDeck,
    done: false,
    pending: false,
    ready: false,
    skips: false,
    turn: nothing,
    editWords: nothing,
    takesWords: () => false,
    named: () => undefined,
    say: () => "message",
    tryAgain,
  }
}
