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
  observeAnswerDelivery,
  watchUnconfirmedAnswers,
  resendMessage,
  sendMessage,
  setComposerText,
  type AnswerDelivery,
  type QuestionOutcome,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { decisionWordsKept } from "@nessa/client/internal"
import { messageText } from "../../model/transcript"
import {
  selectAnswerableDecisions,
  selectComposerDraft,
  selectOutbox,
  selectSession,
} from "../../adapters/store/selectors"
import {
  entryOf,
  openViewer,
  pendingAnswer,
  questionAnswer,
  viewerReducer,
  writtenOn,
  type SendOutcomeWord,
  type SentMessage,
  type ViewerEvent,
  type ViewerState,
} from "../../model/decisions-viewer"
import { waitingDecisions, type WaitingDecision } from "../../model/waiting-decisions"
import { resendable } from "../failure-copy"
import { useReadDecisionsNow } from "../chrome/decisions-source"

export type ViewerChange = (event: ViewerEvent) => {
  readonly before: ViewerState
  readonly after: ViewerState
}

export interface AnswerOptions {
  readonly retryId?: string
  readonly returning?: true
  readonly choice?: number
  readonly spoken?: true
  readonly voiceGrantId?: string
}

export interface DecisionAnswers {
  readonly viewer: ViewerState
  readonly change: ViewerChange
  readonly read: () => ViewerState
  readonly send: (
    decision: WaitingDecision,
    text: string,
    options?: AnswerOptions,
  ) => Promise<boolean>
  readonly answer: (decision: WaitingDecision, skip?: boolean) => Promise<boolean>
  readonly hold: (
    decision: WaitingDecision,
    text: string,
    options?: Omit<AnswerOptions, "retryId">,
  ) => boolean
  readonly unhold: (item: string) => void
  readonly release: () => void
}

export const answerHoldMs = 4000

export const failureWords: Record<Exclude<SendOutcomeWord, "sent">, string> = {
  "not-asked": "Not sent: this chat no longer asks it.",
  unconfirmed: "Message sent. Check the chat to see whether the decision was recorded.",
  failed: "Not sent. Send it again, or answer another way.",
  unknown:
    "Not known if it was sent. If the chat does not show it, write it as a message.",
}

const outcomeWords: Record<AnswerDelivery, SendOutcomeWord | "awaiting-transcript"> = {
  sent: "sent",
  stale: "not-asked",
  "not-asked": "failed",
  "too-long": "failed",
  unknown: "unknown",
  "awaiting-transcript": "awaiting-transcript",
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
    case "different":
    case "unknown":
      return "unknown"
  }
}

export function useWaitingAnswer(decision: WaitingDecision | undefined) {
  const viewer = useDecisionAnswersIfAny()?.viewer
  const message = viewer && decision && entryOf(viewer.messages, decision.item)
  return useWorkspaceSelector(
    (state) =>
      !!viewer &&
      !!decision &&
      entryOf(viewer.flights, decision.sessionId) === decision.item &&
      !!message &&
      selectOutbox(state, decision.sessionId).some(
        (row) => row.id === message.id && row.delivery?.state === "waiting",
      ),
  )
}

const AnswersContext = createContext<DecisionAnswers | null>(null)

export function returnWords(
  store: ReturnType<typeof useWorkspaceStore>,
  sessionId: string,
  words: readonly string[],
) {
  const now = selectComposerDraft(store.getState(), sessionId)?.text ?? ""
  const text = [...(now.trim() ? [now] : []), ...words].join("\n\n")
  store.dispatch(setComposerText({ sessionId, text }))
}

function useWordsKept(
  viewer: ViewerState,
  listed: readonly WaitingDecision[],
  change: ViewerChange,
) {
  const store = useWorkspaceStore()
  const written = useRef(
    new Map<string, { sessionId: string; words: Map<string, string> }>(),
  )
  useEffect(() => {
    const kept = written.current
    const items = new Set(listed.map((each) => each.item))
    for (const item of items) kept.delete(item)
    for (const each of listed) {
      const words = writtenOn(viewer, each)
      if (!words) continue
      const entry = kept.get(each.item) ?? { sessionId: each.sessionId, words: new Map() }
      entry.words.set(each.ask.askId, words)
      kept.set(each.item, entry)
    }
    for (const [item, { sessionId, words }] of kept) {
      if (items.has(item) || entryOf(viewer.going, item)) continue
      const state = store.getState()
      const session = selectSession(state, sessionId)
      if (session && waitingDecisions([session]).some((each) => each.item === item))
        continue
      kept.delete(item)
      const sentId = entryOf(viewer.messages, item)?.id
      const failure = entryOf(viewer.failures, item)
      const isSent =
        !viewer.skips.includes(item) &&
        (viewer.answered.some((each) => each.item === item) ||
          failure === "unconfirmed" ||
          failure === "unknown" ||
          selectOutbox(state, sessionId).some((row) => row.id === sentId))
      if (!session || isSent) continue
      for (const askId of words.keys()) change({ type: "undraft", askId })
      returnWords(store, sessionId, [...words.values()])
    }
  }, [change, listed, store, viewer])
}

export function DecisionAnswersProvider({
  children,
  holdMs = answerHoldMs,
}: {
  children: ReactNode
  holdMs?: number
}) {
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const readNow = useReadDecisionsNow()
  const [viewer, setViewer] = useState(() =>
    openViewer(selectAnswerableDecisions(store.getState()), undefined),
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
  const listed = useWorkspaceSelector(selectAnswerableDecisions)
  useEffect(() => {
    change({ type: "listed", listed })
  }, [change, listed])
  useWordsKept(viewer, listed, change)

  const confirm = useCallback(
    async (sessionId: string, askId: string, message: SentMessage) => {
      const decisions = await readNow(sessionId)
      const outcome = decisions?.find((one) => one.ask.askId === askId)?.outcome
      const landed = message.returning
        ? outcome?.state === "returned" &&
          outcome.settledBy === "pill" &&
          outcome.reason === decisionWordsKept(message.text, "returned")
        : outcome?.state === "decided" &&
          outcome.settledBy !== "auto_pick" &&
          outcome.text === decisionWordsKept(message.text, "decided")
      return landed ? ("sent" as const) : ("unconfirmed" as const)
    },
    [readNow],
  )

  const active = useRef<AbortController | null>(null)
  useEffect(() => {
    const lifetime = new AbortController()
    active.current = lifetime
    const stop = watchUnconfirmedAnswers(
      store,
      async (sessionId, item, messageId, delivered) => {
        const message = pendingAnswer(read(), sessionId, item, messageId)
        if (!message) return
        const outcome = await (delivered ? confirm(sessionId, item, message) : "unknown")
        if (lifetime.signal.aborted) return
        change({
          type: "retired",
          sessionId,
          item,
          messageId,
          outcome,
          listed: selectAnswerableDecisions(store.getState()),
        })
      },
    )
    return () => {
      active.current = null
      stop()
      lifetime.abort()
    }
  }, [change, confirm, read, store])

  const send = useCallback(
    (each: WaitingDecision, text: string, options: AnswerOptions = {}) => {
      const { retryId, returning, spoken, voiceGrantId } = options
      const lifetime = active.current
      if (!lifetime) return Promise.resolve(false)
      const askId = each.ask.askId
      const sessionId = each.sessionId
      const current = selectAnswerableDecisions(store.getState())
      const prior = entryOf(read().messages, askId)
      const candidate = retryId ?? (prior?.text === text ? prior.id : undefined)
      const retry = selectOutbox(store.getState(), sessionId).find(
        (row) =>
          row.id === candidate &&
          row.expectedAskId === askId &&
          row.returnsAsk === returning &&
          row.delivery?.state === "failed" &&
          messageText(row) === text.trim(),
      )
      if (retryId !== undefined && !retry) return Promise.resolve(false)
      const choice =
        options.choice ?? (retry && prior?.id === retry.id ? prior.choice : undefined)
      const message: SentMessage = {
        id: retry?.id ?? crypto.randomUUID(),
        text,
        ...(returning ? { returning } : {}),
        ...(choice === undefined ? {} : { choice }),
        ...(spoken ? { spoken } : {}),
        ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
      }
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
        : sendMessage({
            sessionId,
            text,
            messageId: message.id,
            expectedAskId: askId,
            ...(returning ? { returnsAsk: true as const } : {}),
            ...(spoken ? { spoken: true as const } : {}),
            ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
            initiator: "person",
          })
      return observeAnswerDelivery(
        store,
        sessionId,
        message.id,
        going,
        lifetime.signal,
      ).then(async (result) => {
        if (!result || lifetime.signal.aborted) return false
        const word =
          result === "sent"
            ? await confirm(sessionId, askId, message)
            : outcomeWords[result]
        if (lifetime.signal.aborted) return false
        change({
          type: "settled",
          sessionId,
          item: askId,
          outcome: word,
          listed: selectAnswerableDecisions(store.getState()),
        })
        return word === "sent"
      })
    },
    [change, confirm, read, store],
  )

  const answer = useCallback(
    (each: WaitingDecision, skip = false) => {
      const { sessionId, item, page } = each
      const current = selectAnswerableDecisions(store.getState())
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
          listed: selectAnswerableDecisions(store.getState()),
        })
        return word === "sent"
      })
    },
    [change, dispatch, read, store],
  )

  const holdTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const stopTimer = useCallback(() => {
    if (holdTimer.current !== undefined) clearTimeout(holdTimer.current)
    holdTimer.current = undefined
  }, [])
  useEffect(() => stopTimer, [stopTimer])

  const release = useCallback(
    (item?: string) => {
      const held = read().held
      if (item !== undefined && held?.item !== item) return
      stopTimer()
      if (!held) return
      change({ type: "release", item: held.item })
      const decision = selectAnswerableDecisions(store.getState()).find(
        (each) =>
          each.sessionId === held.sessionId && each.item === held.item && !each.page,
      )
      if (decision)
        void send(decision, held.text, {
          ...(held.returning ? { returning: held.returning } : {}),
          ...(held.choice === undefined ? {} : { choice: held.choice }),
          ...(held.spoken ? { spoken: held.spoken } : {}),
          ...(held.voiceGrantId === undefined ? {} : { voiceGrantId: held.voiceGrantId }),
        })
      else change({ type: "refused", item: held.item, outcome: "not-asked" })
    },
    [change, read, send, stopTimer, store],
  )

  const hold = useCallback(
    (
      each: WaitingDecision,
      text: string,
      options: Omit<AnswerOptions, "retryId"> = {},
    ) => {
      const { returning, choice, spoken, voiceGrantId } = options
      const earlier = read().held
      if (earlier && earlier.item !== each.item) release(earlier.item)
      const { before, after } = change({
        type: "hold",
        sessionId: each.sessionId,
        item: each.item,
        text,
        ...(returning ? { returning } : {}),
        ...(choice === undefined ? {} : { choice }),
        ...(spoken ? { spoken } : {}),
        ...(voiceGrantId === undefined ? {} : { voiceGrantId }),
        listed: selectAnswerableDecisions(store.getState()),
      })
      if (after === before) return false
      stopTimer()
      if (holdMs > 0) holdTimer.current = setTimeout(() => release(each.item), holdMs)
      else release(each.item)
      return true
    },
    [change, holdMs, read, release, stopTimer, store],
  )

  const unhold = useCallback(
    (item: string) => {
      if (read().held?.item !== item) return
      stopTimer()
      change({ type: "unhold", item })
    },
    [change, read, stopTimer],
  )

  const answers = useMemo(
    () => ({ viewer, change, read, send, answer, hold, unhold, release }),
    [viewer, change, read, send, answer, hold, unhold, release],
  )
  return <AnswersContext.Provider value={answers}>{children}</AnswersContext.Provider>
}

export function useDecisionAnswersIfAny(): DecisionAnswers | null {
  return useContext(AnswersContext)
}

export function useRetryMessage(sessionId: string) {
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const send = useDecisionAnswersIfAny()?.send
  return useCallback(
    async (messageId: string) => {
      const state = store.getState()
      const row = selectOutbox(state, sessionId).find((each) => each.id === messageId)
      if (row?.delivery?.state !== "failed" || !resendable(row.delivery)) return
      if (row.expectedAskId === undefined) {
        await dispatch(resendMessage({ sessionId, messageId, initiator: "person" }))
        return
      }
      const decision = selectAnswerableDecisions(state).find(
        (each) =>
          each.sessionId === sessionId && !each.page && each.item === row.expectedAskId,
      )
      if (decision)
        await send?.(decision, messageText(row), {
          retryId: row.id,
          ...(row.returnsAsk ? { returning: row.returnsAsk } : {}),
        })
      else await dispatch(resendMessage({ sessionId, messageId, initiator: "person" }))
    },
    [dispatch, send, sessionId, store],
  )
}

export function useDecisionAnswers(): DecisionAnswers {
  const answers = useContext(AnswersContext)
  if (!answers) throw new Error("useDecisionAnswers needs a DecisionAnswersProvider")
  return answers
}
