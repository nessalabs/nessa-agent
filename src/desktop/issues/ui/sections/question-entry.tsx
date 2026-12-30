import {
  createContext,
  useContext,
  useMemo,
  useState,
  type Dispatch,
  type ReactNode,
  type SetStateAction,
} from "react"
import { boardGateway } from "../../model/board-key"
import { Button } from "@nessa-ui/react/button"
import { QuestionnaireChoice, QuestionnaireChoices } from "@nessa-ui/react/questionnaire"
import type { IssueEntry } from "@nessa/client/internal"
import {
  answerText,
  entryOf,
  failureWords,
  fitsInline,
  openDecisions,
  selectWaitingDecisions,
  suggested,
  useDecisionAnswers,
  useDecisionRecords,
  useDecisions,
  type WaitingDecision,
} from "../../../workspace"
import { useWorkspaceSelector } from "../../../workspace/adapters/store/hooks"
import { screeningLabel } from "../../../workspace/model/waiting-decisions"
import { qualifyEntityId } from "../../../workspace/model/gateway-id"
import { decidedRows, questionView, type DecidedRow } from "../../model/question-entry"
import { useAge } from "../issue-card"

export interface QuestionEntryProps {
  readonly project: string
  readonly issueId: string
  readonly entry: IssueEntry
  readonly decision: NonNullable<IssueEntry["decision"]>
  readonly onOpenThread: (threadId: string) => void
}

export interface BoundAsk {
  readonly sessionId: string
  readonly askId: string
}

interface Answering {
  readonly bound: BoundAsk | null
  readonly bind: Dispatch<SetStateAction<BoundAsk | null>>
}

const AnsweringContext = createContext<Answering>({ bound: null, bind: () => {} })

export function unbound(current: BoundAsk | null, answered: BoundAsk): BoundAsk | null {
  return current?.sessionId === answered.sessionId && current.askId === answered.askId
    ? null
    : current
}

export function IssueAnswering({ children }: { children: ReactNode }) {
  const [bound, bind] = useState<BoundAsk | null>(null)
  const answering = useMemo(() => ({ bound, bind }), [bound])
  return (
    <AnsweringContext.Provider value={answering}>{children}</AnsweringContext.Provider>
  )
}

export function useWaitingAsk(
  sessionId: string | undefined,
  askId: string | undefined,
): WaitingDecision | undefined {
  return useWorkspaceSelector((state) =>
    sessionId && askId
      ? selectWaitingDecisions(state).find(
          (each) => each.sessionId === sessionId && each.ask.askId === askId,
        )
      : undefined,
  )
}

export function useOwnWordsAnswer() {
  const { bound, bind } = useContext(AnsweringContext)
  const answers = useDecisionAnswers()
  const waiting = useWaitingAsk(bound?.sessionId, bound?.askId)
  const draft = bound ? entryOf(answers.viewer.drafts, bound.askId) : undefined
  if (!bound || !waiting || !draft || !("own" in draft)) return null
  if (answers.viewer.decided.includes(waiting.ask.askId)) return null
  const askId = waiting.ask.askId
  const sending = entryOf(answers.viewer.flights, waiting.sessionId) !== undefined
  const failure = entryOf(answers.viewer.failures, askId)
  return {
    askId,
    agent: waiting.agent,
    text: draft.own,
    sending,
    failure: failure && failure !== "sent" ? failureWords[failure] : undefined,
    unsure: answers.viewer.unsure.includes(askId),
    write: (own: string) => answers.change({ type: "draft", askId, draft: { own } }),
    cancel: () => {
      answers.change({ type: "undraft", askId })
      bind(null)
    },
    send: () => {
      const text = answerText(waiting.ask, { own: draft.own })
      if (!text) return Promise.resolve(false)
      return answers.send(waiting, text).then((sent) => {
        if (sent)
          bind((current) => unbound(current, { sessionId: waiting.sessionId, askId }))
        return sent
      })
    },
  }
}

export function useDecidedRows(
  project: string,
  entries: readonly IssueEntry[],
): DecidedRow[] {
  const gatewayId = boardGateway(project)
  const seen = new Set<string>()
  const asked = entries.flatMap((entry) =>
    entry.decision && !seen.has(entry.entryId) && seen.add(entry.entryId)
      ? [
          {
            entryId: entry.entryId,
            sessionId: qualifyEntityId(gatewayId, entry.decision.sessionId),
            askId: entry.decision.decisionId,
          },
        ]
      : [],
  )
  const answers = useDecisionAnswers()
  const records = useDecisionRecords(asked.map((each) => each.sessionId))
  const waiting = useWorkspaceSelector(selectWaitingDecisions)
  return decidedRows(
    asked.map((each) => ({
      entryId: each.entryId,
      askId: each.askId,
      waiting: waiting.find(
        (listed) =>
          listed.sessionId === each.sessionId && listed.ask.askId === each.askId,
      ),
      held: answers.viewer.decided.includes(each.askId),
      sent: entryOf(answers.viewer.messages, each.askId),
      record: records.get(each.sessionId) ?? { state: "none" },
    })),
  )
}

export function QuestionEntry({ project, decision, onOpenThread }: QuestionEntryProps) {
  const sessionId = qualifyEntityId(boardGateway(project), decision.sessionId)
  const askId = decision.decisionId
  const answers = useDecisionAnswers()
  const { bound, bind } = useContext(AnsweringContext)
  const waiting = useWaitingAsk(sessionId, askId)
  const record = useDecisions(sessionId)
  const view = questionView({
    askId,
    waiting,
    held: answers.viewer.decided.includes(askId),
    sent: entryOf(answers.viewer.messages, askId),
    record,
  })
  const when = useAge(view.kind === "decided" ? (view.atMs ?? 0) : 0)

  switch (view.kind) {
    case "reading":
      return null
    case "unread":
      return (
        <p className="issue-question-line" data-question-state="unread">
          <span>This question's answer could not be read.</span>
          {record.state === "failed" ? (
            <Button variant="plain" size="24" onClick={record.retry}>
              Try again
            </Button>
          ) : null}
        </p>
      )
    case "decided":
      return (
        <p className="issue-question-line" data-question-state="decided">
          <span>{view.auto ? "Picked for you" : "Decided"}</span>
          <strong>{view.answer}</strong>
          <span className="issue-question-when">
            · {view.atMs === undefined || when === "now" ? "just now" : `${when} ago`}
          </span>
        </p>
      )
    case "returned":
      return (
        <p className="issue-question-line" data-question-state="returned">
          <span>Sent back</span>
          <strong>{view.reason}</strong>
        </p>
      )
    case "replaced":
      return (
        <p className="issue-question-line" data-question-state="replaced">
          Asked again in the chat
        </p>
      )
    case "withdrawn":
      return (
        <p className="issue-question-line" data-question-state="withdrawn">
          No longer asked: access ended
        </p>
      )
    case "forgotten":
      return (
        <p className="issue-question-line" data-question-state="forgotten">
          This question is no longer kept
        </p>
      )
    case "screening":
      return (
        <p className="issue-question-line" data-question-state="screening">
          {screeningLabel}
        </p>
      )
    case "elsewhere":
      return (
        <p className="issue-question-line" data-question-state="elsewhere">
          <span>Waits on you in the chat</span>
          <Button variant="plain" size="24" onClick={() => onOpenThread(sessionId)}>
            Open chat
          </Button>
        </p>
      )
    case "open":
      return (
        <OpenQuestion
          waiting={view.waiting}
          writing={bound?.askId === askId}
          onWriteBelow={() => {
            const draft = entryOf(answers.viewer.drafts, askId)
            answers.change({
              type: "draft",
              askId,
              draft: { own: draft && "own" in draft ? draft.own : "" },
            })
            bind({ sessionId, askId })
          }}
        />
      )
  }
}

function OpenQuestion({
  waiting,
  writing,
  onWriteBelow,
}: {
  waiting: WaitingDecision
  writing: boolean
  onWriteBelow: () => void
}) {
  const answers = useDecisionAnswers()
  const { ask, sessionId } = waiting
  const askId = ask.askId
  const draft = entryOf(answers.viewer.drafts, askId)
  const sending = entryOf(answers.viewer.flights, sessionId) !== undefined
  const answering = entryOf(answers.viewer.flights, sessionId) === askId
  const unsure = answers.viewer.unsure.includes(askId)
  const failure = entryOf(answers.viewer.failures, askId)
  const failed = failure && failure !== "sent" ? failureWords[failure] : undefined

  if (!fitsInline(ask)) {
    const pick = suggested(ask)
    return (
      <div
        className="issue-question"
        data-question-state="open"
        data-question-size="full"
      >
        <p className="issue-question-ask">{ask.question}</p>
        <p className="issue-question-sum">
          {ask.choices.length} choices
          {pick ? ` · ${waiting.agent} suggests ${pick.label}` : ""}
        </p>
        <div className="issue-question-actions">
          <Button
            variant="inverse"
            size="28"
            press="scale"
            data-question-open=""
            onClick={() => openDecisions({ sessionId, askId })}
          >
            Open decision
          </Button>
        </div>
      </div>
    )
  }

  const picked = draft && "choice" in draft ? [String(draft.choice)] : []
  const text = draft && "choice" in draft ? answerText(ask, draft) : undefined
  const ready = text !== undefined && !sending && !unsure
  return (
    <div
      className="issue-question"
      data-question-state="open"
      data-question-size="inline"
      aria-busy={answering || undefined}
    >
      <QuestionnaireChoices
        variant="plain"
        className="issue-question-choices"
        aria-label={ask.question}
        value={picked}
        onValueChange={(value) => {
          const chosen = value[0]
          if (chosen !== undefined && !sending)
            answers.change({ type: "draft", askId, draft: { choice: Number(chosen) } })
        }}
      >
        {ask.choices.map((choice, at) => (
          <QuestionnaireChoice
            key={choice.label}
            value={String(at)}
            disabled={sending || unsure}
            className="issue-question-choice"
            data-question-choice={choice.label}
          >
            <span className="issue-question-label">{choice.label}</span>
            {at === ask.recommended ? (
              <span className="issue-question-suggested">Suggested</span>
            ) : (
              <span />
            )}
            <span className="issue-question-then">{choice.consequence}</span>
          </QuestionnaireChoice>
        ))}
      </QuestionnaireChoices>
      {draft && "choice" in draft && draft.note ? (
        <p className="issue-question-then">{draft.note}</p>
      ) : null}
      {failed ? (
        <p role="status" className="issue-question-failure" data-question-failure="">
          {failed}
        </p>
      ) : null}
      <div className="issue-question-foot">
        <button
          type="button"
          className="issue-question-hint"
          aria-pressed={writing}
          disabled={sending || unsure}
          data-question-own=""
          onClick={onWriteBelow}
        >
          Something else? Write it below.
        </button>
        <Button
          variant="inverse"
          size="28"
          press="scale"
          disabled={!ready}
          data-question-send=""
          onClick={() => {
            if (ready && text) void answers.send(waiting, text)
          }}
        >
          {answering ? "Sending" : "Send"}
        </Button>
      </div>
    </div>
  )
}
