/**
 * The window's one holder of answers to decisions: what the person picked
 * but has not sent, which answers are going, and which asks were answered
 * here. The Decisions view and an issue's question entry both answer through
 * it, so one ask never gets two answers from two places, and a pick made in
 * one shows in the other. It lives as long as the window, not either view.
 *
 * The rules are the viewer reducer's (`decisions-viewer.ts`); this only runs
 * the send it admits. An ask answered here is held as answered while the
 * window's list still shows it, and a read of the chat's decisions started
 * after the answer lets it go when the ask waits again (an auto-pick taken
 * back), so the gateway's record always has the last word.
 */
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
  resendMessage,
  sendMessage,
  type SendOutcome,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { selectOutbox, selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  openViewer,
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
}

export const failureWords: Record<Exclude<SendOutcomeWord, "sent">, string> = {
  "not-asked": "Not sent: this chat no longer asks it.",
  failed: "Not sent. Send again, or answer in the chat.",
  unknown: "Not known if it was sent. Check the chat before answering again.",
}

const outcomeWords: Record<SendOutcome, SendOutcomeWord> = {
  sent: "sent",
  "not-asked": "failed",
  unknown: "unknown",
  refused: "failed",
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
      const prior = read().messages[askId]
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
        askId,
        message,
        listed: current,
      })
      const admitted =
        after.flights[sessionId] === askId && before.flights[sessionId] !== askId
      if (!admitted) {
        const asked = current.some(
          (one) => one.sessionId === sessionId && one.ask.askId === askId,
        )
        if (!asked) change({ type: "refused", askId, outcome: "not-asked" })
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
          askId,
          outcome: word,
          listed: selectWaitingDecisions(store.getState()),
        })
        if (word === "sent" && settled.decided.includes(askId))
          void readNow(sessionId).then((decisions) => {
            const record = decisions?.find((one) => one.ask.askId === askId)
            if (record?.outcome.state === "waiting") change({ type: "released", askId })
          })
        return word === "sent"
      })
    },
    [change, dispatch, read, readNow, store],
  )

  const answers = useMemo(
    () => ({ viewer, change, read, send }),
    [viewer, change, read, send],
  )
  return <AnswersContext.Provider value={answers}>{children}</AnswersContext.Provider>
}

export function useDecisionAnswers(): DecisionAnswers {
  const answers = useContext(AnswersContext)
  if (!answers) throw new Error("useDecisionAnswers needs a DecisionAnswersProvider")
  return answers
}
