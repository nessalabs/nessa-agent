import { useEffect, useRef, useState, type KeyboardEvent } from "react"
import { boardGateway } from "../model/board-key"
import { inNewTab, type OpenIssue } from "./open-issue"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import { ProviderMeta } from "./provider-cards"
import type { IssueCard, ProviderBoardCard } from "@nessa/client/internal"
import { groupLabels, type ListRow } from "../model/issue-list"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { selectGateway } from "../../workspace/adapters/store/selectors"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { LeadName, useAge } from "./issue-card"
import { NeedsYouMark, StatusRing } from "./issue-glyphs"
import { computersOf } from "../model/computers"
import { computerIcon } from "./computers"

export const listRowHeight = 40

const overscan = 8

export function IssuesList({
  partial = false,
  projectOf,
  computerOf,
  rows,
  pending,
  onOpen,
  onPeek,
  startAt,
}: {
  partial?: boolean
  projectOf: (card: IssueCard) => string
  computerOf?: (card: IssueCard) => string | undefined
  rows: readonly ListRow<IssueCard | ProviderBoardCard>[]
  pending: (issueId: string) => boolean
  onOpen: OpenIssue
  onPeek: (issueId: string) => void
  startAt?: string | null
}) {
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const focused = document.activeElement
    if (!focused || focused === document.body) box.current?.focus({ preventScroll: true })
  }, [])
  const [height, setHeight] = useState(480)
  const [active, setActive] = useState<string | null>(startAt ?? null)
  const list = useRef<HTMLElement>(null)
  const [top, setTop] = useState(0)
  useEffect(() => {
    const element = box.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setHeight(Math.max(listRowHeight, Math.floor(entry.contentRect.height)))
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  const issueRows = rows.filter((row) => row.kind === "issue")
  const step = (by: number) => {
    if (issueRows.length === 0) return
    const at = issueRows.findIndex((row) => row.card.issueId === active)
    const next = issueRows[Math.min(issueRows.length - 1, Math.max(0, at + by))]
    if (!next) return
    setActive(next.card.issueId)
    const index = rows.indexOf(next)
    const element = list.current
    if (element) {
      const at = index * listRowHeight
      if (at < element.scrollTop) element.scrollTop = at
      else if (at + listRowHeight > element.scrollTop + element.clientHeight)
        element.scrollTop = at + listRowHeight - element.clientHeight
    }
  }
  const activeIndex = active
    ? rows.findIndex((row) => row.kind === "issue" && row.card.issueId === active)
    : -1
  const shown = activeIndex >= 0 ? active : null
  const shownTop = Math.min(top, Math.max(0, rows.length * listRowHeight - height))
  const mounted =
    activeIndex >= 0 &&
    activeIndex >= Math.floor(shownTop / listRowHeight) - overscan &&
    activeIndex < Math.ceil((shownTop + height) / listRowHeight) + overscan
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.metaKey || event.ctrlKey || event.altKey) return
    if (event.key === "j" || event.key === "ArrowDown") step(1)
    else if (event.key === "k" || event.key === "ArrowUp") step(-1)
    else if (event.key === "Enter" && shown) onOpen(shown)
    else if (event.key === " " && shown) onPeek(shown)
    else return
    event.preventDefault()
  }
  return (
    <div
      ref={box}
      className="issues-list"
      data-flat={(rows.length > 0 && rows[0]?.kind !== "group") || undefined}
      role="listbox"
      aria-label="Tasks"
      aria-activedescendant={mounted ? `issue-row-${shown}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
    >
      <VirtualList
        ref={list}
        className="issues-list-rows"
        onScroll={(event) => setTop(event.currentTarget.scrollTop)}
        items={rows}
        getKey={(row) => (row.kind === "group" ? `group-${row.group}` : row.card.issueId)}
        rowHeight={listRowHeight}
        height={height}
        overscan={overscan}
      >
        {(row) =>
          row.kind === "group" ? (
            <div className="issues-list-group" role="presentation" data-group={row.group}>
              {row.group === "waiting" ? (
                <NeedsYouMark />
              ) : (
                <StatusRing status={row.group} />
              )}
              <span>{groupLabels[row.group]}</span>
              {!partial ? (
                <span className="issues-count nessa-count">{row.count}</span>
              ) : null}
            </div>
          ) : (
            <div
              className="issues-list-cell"
              data-first={row.first || undefined}
              data-last={row.last || undefined}
            >
              <div
                id={`issue-row-${row.card.issueId}`}
                role="option"
                aria-selected={row.card.issueId === active}
                className={
                  "native" in row.card
                    ? "issues-list-row issue-provider-row"
                    : "issues-list-row"
                }
                data-active={row.card.issueId === active || undefined}
                data-pending={pending(row.card.issueId) || undefined}
                onClick={(event) => {
                  setActive(row.card.issueId)
                  onOpen(row.card.issueId, inNewTab(event))
                }}
              >
                <StatusRing status={row.status} />
                {"native" in row.card ? (
                  <>
                    <span className="issue-title">{row.card.title}</span>
                    <ProviderMeta card={row.card} />
                  </>
                ) : (
                  <ListRowView
                    project={projectOf(row.card)}
                    computer={computerOf?.(row.card)}
                    card={row.card}
                  />
                )}
              </div>
            </div>
          )
        }
      </VirtualList>
    </div>
  )
}

function ListRowView({
  project,
  computer,
  card,
}: {
  project: string
  computer: string | undefined
  card: IssueCard
}) {
  const age = useAge(card.updatedAtMs)
  return (
    <>
      <span className="issue-number">{card.number}</span>
      <span className="issue-title">{card.title}</span>
      <span className="issues-list-labels">
        {computer ? <ComputerTag gatewayId={computer} /> : null}
        {card.childCount > 0 ? (
          <span
            className="issues-list-subs"
            aria-label={`${card.doneChildren} of ${card.childCount} sub-tasks done`}
          >
            {card.doneChildren}/{card.childCount}
          </span>
        ) : null}
      </span>
      <LeadName project={project} card={card} />
      {card.lead ? <RunsOn project={project} /> : <span className="issues-list-place" />}
      <span className="issue-age">{age}</span>
    </>
  )
}

function ComputerTag({ gatewayId }: { gatewayId: string }) {
  const computer = useWorkspaceSelector((state) => selectGateway(state, gatewayId))
  if (!computer) return null
  const shown = computersOf([computer])[0]
  if (!shown) return null
  return (
    <span className="issues-list-computer" data-computer={shown.kind}>
      <DesktopIcon name={computerIcon(shown)} size={12} />
      {shown.label}
    </span>
  )
}

function RunsOn({ project }: { project: string }) {
  const gateway = useWorkspaceSelector((state) =>
    selectGateway(state, boardGateway(project)),
  )
  const computer = gateway ? computersOf([gateway])[0] : undefined
  if (!computer || computer.kind === "local")
    return (
      <span className="issues-list-place" data-place="local">
        <span className="sr-only">Runs on this computer</span>
      </span>
    )
  const words =
    computer.kind === "cloud" ? "Runs in the cloud" : `Runs on ${computer.label}`
  return (
    <span className="issues-list-place" data-place={computer.kind} title={words}>
      <DesktopIcon name={computerIcon(computer)} size={14} />
      <span className="sr-only">{words}</span>
    </span>
  )
}
