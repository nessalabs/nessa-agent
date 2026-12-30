import { Saying } from "../../../../conversation"
import {
  memo,
  useMemo,
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
} from "react"
import { DesktopIcon } from "../../../ui/icons"
import { tooltip } from "../../../ui/tooltip"
import { useNow } from "../../../../clock"
import { labelOf } from "../../../adapters/key-bindings"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { useSessionModels } from "../../adapters/store/remembered-session"
import {
  selectAnswer,
  selectChannel,
  selectSession,
  selectTakesMessages,
  selectTranscript,
  selectTranscriptFailure,
} from "../../adapters/store/selectors"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import { answeredElsewhere, answering } from "../../application/workspace-state"
import { peekOf } from "../../model/overview/peek"
import { FolderAskCard } from "../transcript/folder-ask-card"
import { PublishAskFacts } from "../transcript/publish-ask-card"
import { shownWhole } from "../../model/transcript"
import { sessionTime } from "../../model/time-labels"
import { agentName, agentOf, modelName, nowLine } from "../../model/workspace-index"
import { AgentTile } from "../chrome/agent-tile"
import { StatusGlyph } from "../chrome/status-glyph"
import { failureCopy, readFailureCopy } from "../failure-copy"
import {
  answerNamesOf,
  answerTipsOf,
  ApprovalActions,
  ApprovalCommand,
  approvalReason,
} from "../transcript/approval-request"
import { LiveRow } from "../transcript/live-row"
import { Message } from "../transcript/message"
import { QuestionCard } from "../transcript/question-card"
import "../transcript/transcript.css"
import { overviewKeys } from "./overview-keys"
import { HandoverBar } from "../handover/handover-bar"
import { ReplyPill } from "./reply-pill"
import { answeredLabels, type OnAnswer, type Settling } from "./settling"

export const SessionPeek = memo(function SessionPeek({
  sessionId,
  placement,
  settling,
  onOpen,
  onAnswer,
  onLeaveReply,
  replyRef,
}: {
  sessionId: string
  placement: "beside" | "beneath"
  settling: Settling | undefined
  onOpen: (sessionId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
  replyRef?: RefObject<HTMLTextAreaElement | null>
}) {
  const live = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const isTaking = useWorkspaceSelector((state) => selectTakesMessages(state, sessionId))
  const summary = settling?.summary ?? live
  const transcript = useWorkspaceSelector((state) => selectTranscript(state, sessionId))
  const unreadable = useWorkspaceSelector((state) =>
    selectTranscriptFailure(state, sessionId),
  )
  const channel = useWorkspaceSelector((state) =>
    summary ? selectChannel(state, summary.channelId)?.name : undefined,
  )
  const now = useNow(30_000)
  const models = useSessionModels(sessionId)
  const waiting = settling !== undefined || live?.status === "needs-you"
  const approval =
    settling?.approval ?? (waiting ? (transcript?.approvals[0] ?? null) : null)
  const answer = useWorkspaceSelector((state) =>
    approval ? selectAnswer(state, sessionId, approval.id) : undefined,
  )
  const peek = useMemo(() => (transcript ? peekOf(transcript) : null), [transcript])
  if (!summary) return null
  const line = nowLine(summary)
  const running = summary.status === "running" ? (peek?.activity ?? null) : null
  const answerable =
    approval !== null &&
    shownWhole(approval) &&
    !settling &&
    !answering(answer, approval.id) &&
    !answeredElsewhere(answer, approval.id)
  const refused =
    settling || (approval && answeredElsewhere(answer, approval.id))
      ? undefined
      : answer?.failure
  const agent = agentName(agentOf(summary.model))
  const reply = isTaking ? (
    <ReplyPill
      sessionId={sessionId}
      agent={agent}
      fieldRef={replyRef}
      onLeave={onLeaveReply}
    />
  ) : (
    <HandoverBar sessionId={sessionId} />
  )

  return (
    <article className="agents-peek" aria-label={`${summary.title}, at a glance`}>
      <div className="agents-peek-scroll">
        <header className="agents-peek-head">
          <AgentTile model={summary.model} size={32} />
          <div className="agents-peek-titles">
            <h2>{summary.title}</h2>
            <p className="agents-truncate">
              {agent} · {modelName(summary.model, models)}
              {channel ? ` · ${channel}` : ""}
            </p>
          </div>
          <button
            type="button"
            className="workspace-button agents-peek-open"
            {...tooltip("Open chat", { shortcut: labelOf(overviewKeys, "open") })}
            onClick={() => onOpen(sessionId)}
          >
            Open
            <DesktopIcon name="forward" />
          </button>
        </header>

        <div className="agents-peek-now">
          <p className="agents-peek-state" data-status={summary.status}>
            <StatusGlyph status={waiting ? "needs-you" : summary.status} idle />
            <span className="agents-truncate" title={line ?? undefined}>
              {waiting
                ? "Waiting for you"
                : summary.status === "running"
                  ? (line ?? "Working")
                  : "Finished"}
            </span>
            <time dateTime={new Date(summary.updatedAt).toISOString()}>
              {sessionTime(summary.updatedAt, now)}
            </time>
          </p>
        </div>

        {peek && (peek.asked || peek.since.length > 0 || running) ? (
          <section
            className="agents-peek-story"
            aria-label="This turn"
            tabIndex={placement === "beneath" ? 0 : undefined}
            onKeyDown={placement === "beneath" ? keepScrollKeys : undefined}
          >
            {peek.asked ? (
              <Message sessionId={sessionId} message={peek.asked} isNew={false} />
            ) : null}
            {peek.since.map((message) => (
              <Message
                key={message.id}
                sessionId={sessionId}
                message={message}
                isNew={false}
              />
            ))}
            <LiveRow key="live" activity={running} after={peek.since} />
          </section>
        ) : null}

        {transcript?.interactionNotice ? (
          <p
            className="workspace-transcript-notice"
            role="status"
            data-interaction-notice
          >
            {transcript.interactionNotice}
          </p>
        ) : null}
        {(transcript?.questions ?? []).map((question) => (
          <QuestionCard
            key={
              question.key ?? JSON.stringify([question.executionId, question.questionId])
            }
            sessionId={sessionId}
            question={question}
          />
        ))}
        <FolderAskCard sessionId={sessionId} />
        {approval ? (
          <section className="agents-peek-ask" aria-label="Request">
            <p className="agents-peek-reason">
              <Saying said={approvalReason(approval)} />
            </p>
            {approval.publish ? (
              <PublishAskFacts ask={approval.publish} />
            ) : (
              <ApprovalCommand
                command={approval.command}
                name={approval.origin.kind === "app" ? approval.origin.tool : undefined}
              />
            )}
            {refused ? (
              <p className="agents-peek-failure" role="status">
                {failureCopy(refused)}
              </p>
            ) : null}
            {settling ? (
              <p className="agents-peek-answered" data-answer={settling.choice}>
                <DesktopIcon name={settling.choice === "deny" ? "close" : "check"} />
                {answeredLabels[settling.choice]}
              </p>
            ) : (
              <ApprovalActions
                options={approval.options}
                names={answerNamesOf(approval)}
                disabled={!answerable}
                tips={{
                  deny: tooltip(answerTipsOf(approval).deny, {
                    shortcut: labelOf(overviewKeys, "deny"),
                  }),
                  always: tooltip("Allow it now, and whenever it’s asked again", {
                    shortcut: labelOf(overviewKeys, "always"),
                  }),
                  once: tooltip(answerTipsOf(approval).once, {
                    shortcut: labelOf(overviewKeys, "once"),
                  }),
                }}
                onAnswer={(option, at) => {
                  if (answerable) onAnswer(summary, approval, option, at)
                }}
              />
            )}
          </section>
        ) : null}

        {!transcript && unreadable ? (
          <p className="agents-peek-failure" role="status">
            {readFailureCopy(unreadable, "conversation")}
          </p>
        ) : null}
      </div>
      {reply}
    </article>
  )
})

function keepScrollKeys(event: ReactKeyboardEvent<HTMLElement>) {
  if (event.target !== event.currentTarget) return
  const binding = overviewKeys.find((candidate) =>
    matchesChord(event.nativeEvent, candidate.chord, isMac),
  )
  if (
    binding?.command === "next" ||
    binding?.command === "previous" ||
    binding?.command === "first" ||
    binding?.command === "last"
  )
    event.stopPropagation()
}
