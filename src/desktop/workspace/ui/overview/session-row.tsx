import { memo, type KeyboardEvent as ReactKeyboardEvent } from "react"
import { useNow } from "../../../../clock"
import { isMac } from "../../../adapters/platform"
import { matchesChord } from "../../../model/keyboard"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession } from "../../adapters/store/selectors"
import { sessionTime } from "../../model/time-labels"
import { agentName, agentOf } from "../../model/workspace-index"
import { AgentTile } from "../chrome/agent-tile"
import { StatusGlyph } from "../chrome/status-glyph"
import { ListRow } from "../../../ui/list-row"
import { overviewKeys } from "./overview-keys"
import { SessionPeek } from "./session-peek"
import type { OnAnswer } from "./settling"

export const SessionRow = memo(function SessionRow({
  sessionId,
  kind,
  current,
  selected,
  expanded,
  first,
  last,
  onFocus,
  onChoose,
  onOpen,
  onAnswer,
  onLeaveReply,
}: {
  sessionId: string
  kind: "working" | "finished" | "earlier"
  current: boolean
  selected: boolean
  expanded: boolean
  first?: boolean
  last?: boolean
  onFocus: (sessionId: string) => void
  onChoose: (sessionId: string) => void
  onOpen: (sessionId: string) => void
  onAnswer: OnAnswer
  onLeaveReply: () => void
}) {
  const summary = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const now = useNow(30_000)
  if (!summary) return null

  const onKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const binding = overviewKeys.find((candidate) =>
      matchesChord(event.nativeEvent, candidate.chord, isMac),
    )
    if (binding?.command !== "open") return
    event.preventDefault()
    onOpen(sessionId)
  }

  return (
    <div
      role="listitem"
      className="agents-row-item"
      data-first={first || undefined}
      data-last={last || undefined}
    >
      <ListRow
        as="button"
        className="agents-row"
        data-kind={kind}
        data-overview-item={sessionId}
        selected={selected}
        unread={kind === "finished"}
        aria-expanded={expanded}
        tabIndex={current ? 0 : -1}
        aria-label={`${summary.title}. ${agentName(agentOf(summary.model))}, ${kind}.`}
        onFocus={() => onFocus(sessionId)}
        onKeyDown={onKeyDown}
        onClick={() => onChoose(sessionId)}
        onDoubleClick={() => onOpen(sessionId)}
        leading={<AgentTile model={summary.model} size={24} />}
        title={summary.title}
        description={summary.preview}
        trailing={
          kind === "working" ? (
            <StatusGlyph status="running" />
          ) : (
            <span className="agents-row-time">{sessionTime(summary.updatedAt, now)}</span>
          )
        }
      />
      {expanded ? (
        <div className="agents-inline-peek">
          <SessionPeek
            sessionId={sessionId}
            placement="beneath"
            settling={undefined}
            onOpen={onOpen}
            onAnswer={onAnswer}
            onLeaveReply={onLeaveReply}
          />
        </div>
      ) : null}
    </div>
  )
})
