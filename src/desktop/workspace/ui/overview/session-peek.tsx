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
import { Saying } from "../transcript/said"
import { LiveRow } from "../transcript/live-row"
import { Message } from "../transcript/message"
import { QuestionCard } from "../transcript/question-card"
import "../transcript/transcript.css"
import { overviewKeys } from "./overview-keys"
import { HandoverBar } from "../handover/handover-bar"
import { ReplyPill } from "./reply-pill"
import { answeredLabels, type OnAnswer, type Settling } from "./settling"

/**
 * A look into a session without leaving the overview. Under its title,
 * where it stands and — when the source says — what is going on, in a line
 * (`SessionSummary.now`; nothing when it says nothing). Then the turn's
 * story, top to bottom: the person's latest message, everything the agent
 * did and said since, in order, what it is doing now — and, when it waits on
 * the person, the request in full with its answers. The story is drawn with
 * the conversation's own pieces (its messages, the live row), so a session
 * reads the same here as in its pane; it draws the turn's latest parts
 * (`peekOf`), saying where there is more above, which the session shows in
 * full. A long story scrolls within the peek — beside the list, the peek
 * scrolls; beneath a row, the story scrolls in its own bounded height and
 * takes the keyboard to do it, so it is reached and scrolled without a
 * pointer in WebKit too. A reply pill at its foot lets the person answer the
 * agent from here.
 */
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
  /** Beside the list, or opened beneath its row, where its story scrolls on its own. */
  placement: "beside" | "beneath"
  settling: Settling | undefined
  onOpen: (sessionId: string) => void
  onAnswer: OnAnswer
  /** Escape in the reply pill: the keyboard goes back to the list. */
  onLeaveReply: () => void
  replyRef?: RefObject<HTMLTextAreaElement | null>
}) {
  const live = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const isTaking = useWorkspaceSelector((state) => selectTakesMessages(state, sessionId))
  const summary = settling?.summary ?? live
  // Read and kept by the workspace while the overview shows it (`onScreen`).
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
  // Drawn again only when the conversation changes, not on every tick or answer.
  const peek = useMemo(() => (transcript ? peekOf(transcript) : null), [transcript])
  if (!summary) return null
  const line = nowLine(summary)
  // What the agent is doing now, while it works: the story's last line, where its reply will appear.
  const running = summary.status === "running" ? (peek?.activity ?? null) : null
  // Not before all of what it allows is shown (`Approval.loading`).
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
      {/* What it says scrolls above the reply, as a pane's transcript does above its composer. */}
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
            {...tooltip("Open Chat", { shortcut: labelOf(overviewKeys, "open") })}
            onClick={() => onOpen(sessionId)}
          >
            Open
            <DesktopIcon name="forward" />
          </button>
        </header>

        <div className="agents-peek-now">
          <p className="agents-peek-state" data-status={summary.status}>
            <StatusGlyph status={waiting ? "needs-you" : summary.status} idle />
            {/* One line: the state, or while it works what it is doing. */}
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

/**
 * The keys that walk the list scroll the story instead while it has the
 * keyboard, as any scroller's do: they stop here, and the page scrolls it.
 */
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
