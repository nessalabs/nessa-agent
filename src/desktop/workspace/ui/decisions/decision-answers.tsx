import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import {
  answerQuestion,
  resendMessage,
  sendMessage,
  type QuestionOutcome,
  type SendOutcome,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { selectOutbox, selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  entryOf,
  openViewer,
  questionAnswer,
  viewerReducer,
  type SendOutcomeWord,
  type ViewerEvent,
  type ViewerState,
} from "../../model/decisions-viewer"
import type { WaitingDecision } from "../../model/waiting-decisions"
import { useReadDecisionsNow } from "../chrome/decisions-source"

export type ViewerChange = (event: ViewerEvent) => {
  readonly before: ViewerState
  readonly after: ViewerState
}

export interface DecisionAnswers {
  readonly viewer: ViewerState
  readonly change: ViewerChange
  readonly read: () => ViewerState
  readonly send: (decision: WaitingDecision, text: string) => Promise<boolean>
  /**
   * Sends the one answer to the question `decision` is a page of, once every
   * page is decided; or declines it (`skip`), whatever was decided.
   */
  readonly answer: (decision: WaitingDecision, skip?: boolean) => Promise<boolean>
}

export const failureWords: Record<Exclude<SendOutcomeWord, "sent">, string> = {
  "not-asked": "Not sent: this chat no longer asks it.",
  failed: "Not sent. Send again, or answer in the chat.",
  unknown: "Not known if it was sent. Check the chat before answering again.",
}

const outcomeWords: Record<SendOutcome, SendOutcomeWord> = {
  waiting: "unknown",
  sent: "sent",
  "not-asked": "failed",
  unknown: "unknown",
  refused: "failed",
}

function questionWord(outcome: QuestionOutcome): SendOutcomeWord {
  switch (outcome.status) {
    case "sent":
      return "sent"
    case "not-asked":
      return "not-asked"
    case "refused":
      return "failed"
    // Another answer to it is on its way from this window, or this one may
    // have arrived: either way it is not sent again from here.
    case "different":
    case "unknown":
      return "unknown"
  }
}

const AnswersContext = createContext<DecisionAnswers | null>(null)

export function DecisionAnswersProvider({ children }: { children: ReactNode }) {
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const readNow = useReadDecisionsNow()
  const [viewer, setViewer] = useState(() =>
    openViewer(selectWaitingDecisions(store.getState()), undefined),
  )
  const held = useRef(viewer)
  const change = useCallback<ViewerChange>((event) => {
    const before = held.current
    const after = viewerReducer(before, event)
    held.current = after
    if (after !== before) setViewer(after)
    return { before, after }
  }, [])
  const read = useCallback(() => held.current, [])
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  useEffect(() => {
    change({ type: "listed", listed })
  }, [change, listed])

  const send = useCallback(
    (each: WaitingDecision, text: string) => {
      const askId = each.ask.askId
      const sessionId = each.sessionId
      const current = selectWaitingDecisions(store.getState())
      const prior = entryOf(read().messages, askId)
      const retry =
        prior !== undefined &&
        prior.text === text &&
        selectOutbox(store.getState(), sessionId).some(
          (message) => message.id === prior.id && message.delivery?.state === "failed",
        )
      const message = retry ? prior : { id: crypto.randomUUID(), text }
      const { before, after } = change({
        type: "send",
        sessionId,
        item: askId,
        message,
        listed: current,
      })
      const admitted =
        entryOf(after.flights, sessionId) === askId &&
        entryOf(before.flights, sessionId) !== askId
      if (!admitted) {
        const asked = current.some(
          (one) => one.sessionId === sessionId && one.ask.askId === askId,
        )
        if (!asked) change({ type: "refused", item: askId, outcome: "not-asked" })
        return Promise.resolve(false)
      }
      const going = retry
        ? resendMessage({ sessionId, messageId: message.id, initiator: "person" })
        : sendMessage({ sessionId, text, messageId: message.id, initiator: "person" })
      return dispatch(going).then((outcome) => {
        const word = outcomeWords[outcome]
        const { after: settled } = change({
          type: "settled",
          sessionId,
          item: askId,
          outcome: word,
          listed: selectWaitingDecisions(store.getState()),
        })
        if (word === "sent" && settled.decided.includes(askId))
          void readNow(sessionId).then((decisions) => {
            const record = decisions?.find((one) => one.ask.askId === askId)
            if (record?.outcome.state === "waiting")
              change({ type: "released", item: askId })
          })
        return word === "sent"
      })
    },
    [change, dispatch, read, readNow, store],
  )

  const answer = useCallback(
    (each: WaitingDecision, skip = false) => {
      const { sessionId, item, page } = each
      const current = selectWaitingDecisions(store.getState())
      if (!page) return Promise.resolve(false)
      const choices = skip ? null : questionAnswer(read(), current, item)
      const { after } = change({
        type: "send",
        sessionId,
        item,
        listed: current,
        ...(skip ? { skip: true as const } : {}),
      })
      if (entryOf(after.flights, sessionId) !== item) return Promise.resolve(false)
      return dispatch(
        answerQuestion({
          sessionId,
          executionId: page.executionId,
          questionId: page.questionId,
          choices,
          initiator: "person",
          ...(page.sourceKey === undefined ? {} : { key: page.sourceKey }),
        }),
      ).then((outcome) => {
        const word = questionWord(outcome)
        change({
          type: "settled",
          sessionId,
          item,
          outcome: word,
          listed: selectWaitingDecisions(store.getState()),
        })
        return word === "sent"
      })
    },
    [change, dispatch, read, store],
  )

  const answers = useMemo(
    () => ({ viewer, change, read, send, answer }),
    [viewer, change, read, send, answer],
  )
  return <AnswersContext.Provider value={answers}>{children}</AnswersContext.Provider>
}

/** The window's answers, or null where no provider holds them (a test, a lone panel). */
export function useDecisionAnswersIfAny(): DecisionAnswers | null {
  return useContext(AnswersContext)
}

export function useDecisionAnswers(): DecisionAnswers {
  const answers = useContext(AnswersContext)
  if (!answers) throw new Error("useDecisionAnswers needs a DecisionAnswersProvider")
  return answers
}
