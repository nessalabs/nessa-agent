import { useCallback, useId } from "react"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { wholeLabel as count } from "../../model/counts"
import type { NextPart, ScorecardSource } from "../application/ports"
import {
  firstRuns,
  passedLater,
  type After,
  type ChatSpot,
  type Part,
  type ToolGroup,
  type ToolGroupKind,
  type ToolRun,
} from "../model/scorecard"
import { endWords, runsWords } from "../model/words"
import { PartedList } from "./parted-list"
import { ReadPage } from "./read-page"
import { useLatest } from "./use-latest"
import { useParts } from "./use-parts"

const groupIcons: Readonly<Record<ToolGroupKind, DesktopIconRole>> = {
  command: "terminal",
  edit: "edit",
  read: "file",
  search: "search",
  other: "toolCalls",
}

export function ToolGroupRow({
  source,
  sessionId,
  group,
  isStillFailing,
  isOpen,
  onOpen,
  onShowInChat,
}: {
  source: ScorecardSource
  sessionId: string
  group: ToolGroup
  isStillFailing: boolean
  isOpen: boolean
  onOpen: (isOpen: boolean) => void
  onShowInChat: (spot: ChatSpot) => void
}) {
  const runs = useId()
  const { target, latest, failures } = group
  const isOne = group.runs === 1
  return (
    <li data-group={group.key}>
      <button
        type="button"
        className="scorecard-call"
        {...(isOne
          ? { onClick: () => onShowInChat(latest.spot) }
          : {
              "aria-expanded": isOpen,
              "aria-controls": isOpen ? runs : undefined,
              onClick: () => onOpen(!isOpen),
            })}
      >
        <DesktopIcon name={groupIcons[group.kind]} size={16} aria-hidden="true" />
        <code title={target}>{target}</code>
        <span className="scorecard-end">
          {isOne ? (
            <span data-bad={group.isFailing || undefined}>
              {endWords(latest.end, false)}
            </span>
          ) : (
            <>
              {group.isFailing && !isStillFailing ? (
                <>
                  <span data-bad="">Failing</span> ·{" "}
                </>
              ) : failures > 0 ? (
                `${count(failures)} failed · `
              ) : null}
              {runsWords(group)}
            </>
          )}
        </span>
        {isOne ? (
          <span aria-hidden="true" />
        ) : (
          <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
        )}
      </button>
      {isOpen && !isOne ? (
        <div id={runs} className="scorecard-inner">
          <Runs
            source={source}
            sessionId={sessionId}
            group={group}
            onShowInChat={onShowInChat}
          />
        </div>
      ) : null}
    </li>
  )
}

function Runs({
  source,
  sessionId,
  group,
  onShowInChat,
}: {
  source: ScorecardSource
  sessionId: string
  group: ToolGroup
  onShowInChat: (spot: ChatSpot) => void
}) {
  const { key } = group
  const read = useLatest(
    key,
    useCallback(() => source.runs(sessionId, key, firstRuns), [source, sessionId, key]),
  )
  const readMore = useCallback(
    (after: After) => source.moreRuns(sessionId, key, after),
    [source, sessionId, key],
  )
  return (
    <ReadPage read={read}>
      {(first) => (
        <RunList
          first={first}
          readMore={readMore}
          onMoved={read.again}
          isCommand={group.kind === "command"}
          label={group.target}
          onShowInChat={onShowInChat}
        />
      )}
    </ReadPage>
  )
}

function RunList({
  first,
  readMore,
  onMoved,
  isCommand,
  label,
  onShowInChat,
}: {
  first: Part<ToolRun>
  readMore: (after: After) => Promise<NextPart<ToolRun>>
  onMoved: () => void
  isCommand: boolean
  label: string
  onShowInChat: (spot: ChatSpot) => void
}) {
  const parts = useParts(first, readMore, onMoved)
  return (
    <PartedList
      parts={parts}
      label={label}
      className="scorecard-list"
      render={({ id, turn, turnText, spot, end }, at) => {
        const isPassedLater = passedLater(parts.items, at)
        return (
          <li key={id}>
            <button
              type="button"
              className="scorecard-use"
              onClick={() => onShowInChat(spot)}
            >
              <span>Turn {count(turn)}</span>
              <span className="scorecard-cut" title={turnText}>
                {turnText}
              </span>
              <span
                className="scorecard-end"
                data-bad={
                  (isCommand && end.state === "failed" && !isPassedLater) || undefined
                }
              >
                {endWords(end, isPassedLater)}
              </span>
            </button>
          </li>
        )
      }}
    />
  )
}
