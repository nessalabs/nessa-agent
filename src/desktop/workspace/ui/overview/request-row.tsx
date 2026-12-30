import { Saying, shownCommand, spoken } from "../../../../conversation"
import {
  memo,
  type CSSProperties,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
} from "react"
import { useNow } from "../../../../clock"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import { shortcutOf } from "../../../adapters/key-bindings"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectAnswer,
  selectSession,
  selectTranscript,
  selectTranscriptFailure,
} from "../../adapters/store/selectors"
import { answeredElsewhere, answering } from "../../application/workspace-state"
import { requestOf, type Request } from "../../model/overview/request"
import { sessionTime } from "../../model/time-labels"
import { agentName, agentOf } from "../../model/workspace-index"
import { AgentTile, agentTileSide } from "../chrome/agent-tile"

const requestTile = 24
import { failureCopy, readFailureCopy } from "../failure-copy"
import {
  offersChoice,
  optionOf,
  shownWhole,
  type ApprovalOption,
} from "../../model/transcript"
import {
  answerNamesOf,
  approvalReason,
  publishAskLine,
  approvalRequest,
} from "../transcript/approval-request"
import { overviewKeys } from "./overview-keys"
import { SessionPeek } from "./session-peek"
import type { OnAnswer, Settling } from "./settling"

export const RequestRow = memo(function RequestRow({
  sessionId,
  current,
  selected,
  expanded,
  first,
  last,
  settling,
  onFocus,
  onChoose,
  onOpen,
  onAnswer,
  onLeaveReply,
  takesKey,
}: {
  sessionId: string
  current: boolean
  selected: boolean
  expanded: boolean
  first?: boolean
  last?: boolean
  settling: Settling | undefined
  onFocus: (sessionId: string) => void
  onChoose: (sessionId: string) => void
  onOpen: (sessionId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
  takesKey: (event: KeyboardEvent) => boolean
}) {
  const live = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const summary = settling?.summary ?? live
  const transcript = useWorkspaceSelector((state) => selectTranscript(state, sessionId))
  const readFailure = useWorkspaceSelector((state) =>
    selectTranscriptFailure(state, sessionId),
  )
  const request: Request = settling
    ? { kind: "approval", approval: settling.approval }
    : requestOf(transcript, readFailure)
  const approval = request.kind === "approval" ? request.approval : null
  const answer = useWorkspaceSelector((state) =>
    approval ? selectAnswer(state, sessionId, approval.id) : undefined,
  )
  const now = useNow(30_000)
  if (!summary) return null
  const agent = agentName(agentOf(summary.model))
  const agentCommand =
    approval && approval.origin.kind !== "app" && !approval.publish
      ? shownCommand(approval.command)
      : ""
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
  const unreadable = request.kind === "unreadable" ? request.reason : null
  const labelOf = (option: ApprovalOption) =>
    approval?.publish ? answerNamesOf(approval)[option.choice] : option.label
  const denies = approval?.options.filter((option) => option.choice === "deny") ?? []
  const onceOptions = approval?.options.filter((option) => option.choice === "once") ?? []
  const foldedAlways =
    onceOptions.length > 0
      ? approval?.options.find((option) => option.choice === "always")
      : undefined
  const standaloneAlways =
    approval?.options.filter(
      (option) => option.choice === "always" && option !== foldedAlways,
    ) ?? []

  const onKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const binding = overviewKeys.find((candidate) =>
      matchesChord(event.nativeEvent, candidate.chord, isMac),
    )
    if (!binding) {
      if (event.code === "Space" && event.target === event.currentTarget) {
        event.preventDefault()
        onChoose(sessionId)
      }
      return
    }
    const command = binding.command
    if (
      command === "open" ||
      command === "once" ||
      command === "always" ||
      command === "deny"
    ) {
      if (!takesKey(event.nativeEvent)) {
        event.preventDefault()
        event.stopPropagation()
        return
      }
    }
    if (command === "open" && event.target !== event.currentTarget) return
    const answers =
      command === "open"
        ? approval && optionOf(approval, "once")
          ? "once"
          : null
        : command
    if (command === "open" && answers === null) {
      event.preventDefault()
      onOpen(sessionId)
      return
    }
    if (answers !== "once" && answers !== "always" && answers !== "deny") return
    event.preventDefault()
    event.stopPropagation()
    const chosen = approval ? optionOf(approval, answers) : undefined
    if (answerable && chosen) onAnswer(summary, approval, chosen, event.timeStamp)
  }

  const onButton = (event: ReactMouseEvent<HTMLElement>) =>
    event.target instanceof Element && event.target.closest("button") !== null

  return (
    <div
      role="listitem"
      className="agents-row-item"
      data-first={first || undefined}
      data-last={last || undefined}
    >
      <div
        className="agents-request"
        style={
          {
            "--agents-request-tile": `${agentTileSide(requestTile)}px`,
          } as CSSProperties
        }
        data-overview-item={sessionId}
        data-phase={settling?.phase}
        data-answer={settling?.choice}
        role="group"
        tabIndex={current ? 0 : -1}
        aria-label={`${summary.title}. ${approval ? spoken(approvalRequest(approval, agent)) : `${agent} is waiting for you`}.`}
        data-offers-always={
          approval && offersChoice(approval, "always") ? true : undefined
        }
        data-selected={selected || undefined}
        aria-expanded={expanded}
        onFocus={() => onFocus(sessionId)}
        onKeyDown={onKeyDown}
        onClick={(event) => {
          if (!onButton(event)) onChoose(sessionId)
        }}
        onDoubleClick={(event) => {
          if (!onButton(event)) onOpen(sessionId)
        }}
      >
        <AgentTile model={summary.model} size={requestTile} />
        <span className="agents-row-text">
          <span className="agents-row-title agents-truncate">{summary.title}</span>
          {refused || unreadable || agentCommand === "" || approval?.why !== undefined ? (
            <span
              className="agents-request-why agents-truncate"
              title={approval?.why === undefined ? undefined : agentCommand}
            >
              {refused ? (
                <span className="agents-request-failure" role="status">
                  {failureCopy(refused)}
                </span>
              ) : unreadable ? (
                <span className="agents-request-failure" role="status">
                  {readFailureCopy(unreadable, "conversation")}
                </span>
              ) : approval ? (
                <Saying
                  said={
                    approval.publish
                      ? publishAskLine(approval.publish)
                      : approvalReason(approval)
                  }
                />
              ) : (
                summary.preview
              )}
            </span>
          ) : null}
          {agentCommand !== "" &&
          approval?.why === undefined &&
          !refused &&
          !unreadable ? (
            <code className="agents-request-command agents-truncate" title={agentCommand}>
              <bdi dir="ltr">{agentCommand}</bdi>
            </code>
          ) : null}
        </span>
        <span className="agents-request-end">
          <time
            className="agents-row-time"
            dateTime={new Date(summary.updatedAt).toISOString()}
          >
            {sessionTime(summary.updatedAt, now)}
          </time>
          {approval ? (
            <span className="agents-request-actions">
              {denies.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className="workspace-button agents-request-button"
                  data-answer={option.choice}
                  data-option={option.id}
                  tabIndex={current && answerable ? 0 : -1}
                  disabled={!answerable}
                  aria-keyshortcuts={shortcutOf(overviewKeys, "deny")}
                  onClick={(event) => {
                    if (answerable) onAnswer(summary, approval, option, event.timeStamp)
                  }}
                >
                  {labelOf(option)}
                </button>
              ))}
              {onceOptions.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className="workspace-button agents-request-button"
                  data-answer={option.choice}
                  data-option={option.id}
                  data-options={
                    foldedAlways && option === onceOptions[0]
                      ? foldedAlways.id
                      : undefined
                  }
                  data-primary
                  data-default={option === onceOptions[0] || undefined}
                  tabIndex={current && answerable ? 0 : -1}
                  disabled={!answerable}
                  aria-keyshortcuts={
                    option === onceOptions[0]
                      ? ["Enter", shortcutOf(overviewKeys, "once")]
                          .filter(Boolean)
                          .join(" ")
                      : shortcutOf(overviewKeys, "once")
                  }
                  onClick={(event) => {
                    if (!answerable) return
                    const chosen =
                      foldedAlways && option === onceOptions[0] && event.altKey
                        ? foldedAlways
                        : option
                    onAnswer(summary, approval, chosen, event.timeStamp)
                  }}
                >
                  <span className="agents-request-once">{labelOf(option)}</span>
                  {foldedAlways && option === onceOptions[0] ? (
                    <span className="agents-request-always" aria-hidden="true">
                      {foldedAlways.label}
                    </span>
                  ) : null}
                </button>
              ))}
              {standaloneAlways.map((option) => (
                <button
                  key={option.id}
                  type="button"
                  className="workspace-button agents-request-button"
                  data-answer={option.choice}
                  data-option={option.id}
                  data-primary
                  tabIndex={current && answerable ? 0 : -1}
                  disabled={!answerable}
                  aria-keyshortcuts={shortcutOf(overviewKeys, "always")}
                  onClick={(event) => {
                    if (answerable) onAnswer(summary, approval, option, event.timeStamp)
                  }}
                >
                  {option.label}
                </button>
              ))}
            </span>
          ) : request.kind === "question" ? (
            <span className="agents-request-actions">
              <button
                type="button"
                className="workspace-button agents-request-button"
                data-primary
                tabIndex={current ? 0 : -1}
                aria-keyshortcuts={shortcutOf(overviewKeys, "open")}
                onClick={() => onOpen(sessionId)}
              >
                Reply
              </button>
            </span>
          ) : null}
        </span>
      </div>
      {expanded ? (
        <div className="agents-inline-peek">
          <SessionPeek
            sessionId={sessionId}
            placement="beneath"
            settling={settling}
            onOpen={onOpen}
            onAnswer={onAnswer}
            onLeaveReply={onLeaveReply}
          />
        </div>
      ) : null}
    </div>
  )
})
