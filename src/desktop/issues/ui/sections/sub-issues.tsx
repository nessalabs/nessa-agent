import { useState, type MouseEvent } from "react"
import { inNewTab, type OpenIssue } from "../open-issue"
import { Meter } from "@nessa-ui/react/meter"
import type { IssueCard } from "@nessa/client/internal"
import { useWorkspaceSelector } from "../../../workspace/adapters/store/hooks"
import { selectProjectCopy } from "../../adapters/store/issues-store"
import {
  subIssuePlaceholders,
  subIssueRowsShown,
  subIssues,
} from "../../model/sub-issues"
import { useLead } from "../issue-card"
import { statusLabels, type IssueStatusId } from "../../model/board"
import { StatusRing } from "../issue-glyphs"
import { ThreadAvatar } from "../thread-avatar"

export interface SubIssuesProps {
  readonly project: string
  readonly card: IssueCard
  readonly variant: "peek" | "page"
  readonly onOpenIssue: OpenIssue
}

export function SubIssues({ project, card, variant, onOpenIssue }: SubIssuesProps) {
  const copy = useWorkspaceSelector((state) =>
    selectProjectCopy(
      state as unknown as Parameters<typeof selectProjectCopy>[0],
      project,
    ),
  )
  const [all, setAll] = useState(false)
  if (card.childCount === 0) return null
  const list = subIssues(copy, card.issueId)
  const shown = all ? list.rows : list.rows.slice(0, subIssueRowsShown)
  const placeholders = list.reading
    ? Math.max(0, Math.min(card.childCount, subIssuePlaceholders) - list.rows.length)
    : 0
  const done = card.doneChildren
  return (
    <section
      className="issue-subs"
      aria-label="Sub-tasks"
      data-variant={variant}
      data-reading={list.reading || undefined}
    >
      <div className="issue-subs-head">
        <h3>Sub-tasks</h3>
        <span className="issue-subs-count">
          {done} of {card.childCount} done
        </span>
        <Meter
          className="issue-subs-meter"
          tone="good"
          label="Sub-tasks done"
          value={card.childCount ? done / card.childCount : 0}
          valueText={`${done} of ${card.childCount} done`}
        />
      </div>
      <ul className="issue-subs-rows">
        {shown.map(({ card: child, status }) => (
          <li key={child.issueId}>
            <SubIssueRow
              project={project}
              card={child}
              status={status}
              onOpen={(event) => onOpenIssue(child.issueId, inNewTab(event))}
            />
          </li>
        ))}
        {Array.from({ length: placeholders }, (_, index) => (
          <li
            key={`reading-${index}`}
            className="issue-sub-placeholder"
            aria-hidden="true"
          >
            <span />
          </li>
        ))}
      </ul>
      {!all && list.rows.length > subIssueRowsShown ? (
        <button type="button" className="issue-subs-more" onClick={() => setAll(true)}>
          Show all {list.rows.length}
        </button>
      ) : null}
      {list.refused ? (
        <p className="issue-subs-refused">Some sub-tasks could not be read.</p>
      ) : null}
    </section>
  )
}

function SubIssueRow({
  project,
  card,
  status,
  onOpen,
}: {
  project: string
  card: IssueCard
  status: string
  onOpen: (event: MouseEvent<HTMLButtonElement>) => void
}) {
  const lead = useLead(project, card)
  return (
    <button
      type="button"
      className="issue-sub"
      data-issue={card.issueId}
      data-status={status}
      onClick={onOpen}
    >
      <StatusRing status={status} />
      <span className="sr-only">
        {Object.hasOwn(statusLabels, status)
          ? statusLabels[status as IssueStatusId]
          : status}
      </span>
      <span className="issue-sub-number">{card.number}</span>
      <span className="issue-sub-title">{card.title}</span>
      <span className="issue-sub-who">
        {lead.threadId ? (
          <ThreadAvatar
            sessionId={lead.threadId}
            name={lead.title ?? "Lead thread"}
            className="issue-avatar issue-sub-avatar"
            working={lead.state === "working"}
          />
        ) : (
          <span className="issue-sub-none">No one</span>
        )}
      </span>
    </button>
  )
}
