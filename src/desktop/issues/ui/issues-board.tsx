import { useMemo, type CSSProperties } from "react"
import { inNewTab, type OpenIssue } from "./open-issue"
import {
  KanbanBoard,
  KanbanCard,
  KanbanColumn,
  KanbanColumnList,
  type KanbanAcceptsMove,
  type KanbanMove,
} from "@nessa-ui/react/kanban"
import { ProviderMeta } from "./provider-cards"
import type { IssueCard, ProviderBoardCard } from "@nessa/client/internal"
import {
  boardCardHeight,
  boardColumns,
  boardMove,
  type IssueStatusId,
} from "../model/board"
import { boardCards, canMove, shownStatus } from "../model/issue-copy"
import type { IssuesCopy } from "../adapters/store/issues-store"
import { IssueCardFace } from "./issue-card"
import { StatusRing } from "./issue-glyphs"

export function cardsByColumn(copy: IssuesCopy): Record<string, IssueCard[]> {
  const columns: Record<string, IssueCard[]> = {}
  for (const column of boardColumns) columns[column.id] = []
  for (const card of boardCards(copy)) {
    const status = shownStatus(copy, card)
    if (Object.hasOwn(columns, status)) columns[status]?.push(card)
  }
  for (const cards of Object.values(columns)) cards.sort((a, b) => b.number - a.number)
  return columns
}

export function IssuesBoard({
  partial = false,
  providerCards = [],
  project,
  copy,
  tracked,
  known,
  onMove,
  onOpen,
}: {
  partial?: boolean
  providerCards?: readonly ProviderBoardCard[]
  project: string
  copy: IssuesCopy
  tracked: boolean
  known: boolean
  onMove: (move: { issueId: string; to: IssueStatusId }) => void
  onOpen: OpenIssue
}) {
  const columns = useMemo(() => cardsByColumn(copy), [copy])
  const accepts = (move: KanbanAcceptsMove): boolean | string => {
    const card = Object.hasOwn(copy.held, move.cardId)
      ? copy.held[move.cardId]
      : undefined
    if (!card) return false
    if (!canMove(copy, move.cardId)) return "It is still moving."
    const decided = boardMove(
      { status: card.status, mirror: tracked && card.parentId === undefined },
      move.toColumn as IssueStatusId,
    )
    return typeof decided === "string" ? decided : true
  }
  return (
    <KanbanBoard
      className="issues-board"
      style={{ "--issues-columns": boardColumns.length } as CSSProperties}
      readOnly={copy.phase !== "live" || !known}
      onCardMove={(move: KanbanMove) => {
        if (move.toColumn === move.fromColumn) return
        onMove({ issueId: move.cardId, to: move.toColumn as IssueStatusId })
      }}
    >
      {boardColumns.map((column) => {
        const external = providerCards.filter((card) => card.status === column.id)
        const cards = [...(columns[column.id] ?? []), ...external]
        return (
          <KanbanColumn
            key={column.id}
            columnId={column.id}
            aria-label={column.label}
            className="issues-column"
            data-status={column.id}
          >
            <div className="issues-column-head">
              <StatusRing status={column.id} />
              <span className="issues-column-name">{column.label}</span>
              {!partial ? (
                <span className="issues-column-count nessa-count">{cards.length}</span>
              ) : null}
            </div>
            <KanbanColumnList
              aria-label={`${column.label} tasks`}
              className="issues-column-list"
              accepts={accepts}
              virtualize={{ itemHeight: boardCardHeight, overscan: 6 }}
              cardIds={cards.map((card) => card.issueId)}
              renderCard={(cardId) => {
                const card = Object.hasOwn(copy.held, cardId)
                  ? copy.held[cardId]
                  : undefined
                if (!card) {
                  const item = external.find((each) => each.issueId === cardId)
                  return item ? (
                    <KanbanCard
                      cardId={cardId}
                      className="issue-card"
                      aria-label={item.title}
                      onClick={() => onOpen(cardId)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter") onOpen(cardId)
                      }}
                    >
                      <div className="issue-card-face">
                        <span className="issue-card-title">{item.title}</span>
                        <ProviderMeta card={item} />
                      </div>
                    </KanbanCard>
                  ) : null
                }
                const pending = Object.hasOwn(copy.pending, cardId)
                return (
                  <KanbanCard
                    cardId={cardId}
                    className="issue-card"
                    aria-label={`#${card.number} ${card.title}`}
                    disabled={!canMove(copy, cardId)}
                    data-issue={card.number}
                    onClick={(event) => onOpen(cardId, inNewTab(event))}
                    onKeyDown={(event) => {
                      if (
                        event.key === "Enter" &&
                        event.target === event.currentTarget &&
                        event.currentTarget.dataset.lifted !== "true"
                      ) {
                        event.preventDefault()
                        onOpen(cardId)
                      }
                    }}
                  >
                    <IssueCardFace project={project} card={card} pending={pending} />
                  </KanbanCard>
                )
              }}
            />
          </KanbanColumn>
        )
      })}
    </KanbanBoard>
  )
}
