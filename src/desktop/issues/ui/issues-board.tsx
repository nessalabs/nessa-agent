/**
 * The board: one column per open status and Done, each windowed so a column
 * of thousands draws only what is in view. A drop is a request
 * (`application/usecases/move-card.ts`): the card is drawn at its new place
 * from its pending move and cannot be picked up again until the answer. A
 * column refuses, during the drag and in its own words, a move the person
 * may not make (`model/board.ts`).
 */
import { useMemo, type CSSProperties } from "react"
import {
  KanbanBoard,
  KanbanCard,
  KanbanColumn,
  KanbanColumnList,
  type KanbanAcceptsMove,
  type KanbanMove,
} from "@nessa-ui/react/kanban"
import type { IssueCard } from "@nessa/client"
import {
  boardCardHeight,
  boardColumns,
  boardMove,
  type IssueStatusId,
} from "../model/board"
import { canMove, shownStatus } from "../model/issue-copy"
import { inTab, type IssueTab } from "../model/issue-list"
import type { IssuesCopy } from "../adapters/store/issues-slice"
import { IssueCardFace } from "./issue-card"

export function cardsByColumn(copy: IssuesCopy): Record<string, IssueCard[]> {
  const columns: Record<string, IssueCard[]> = {}
  for (const column of boardColumns) columns[column.id] = []
  for (const card of Object.values(copy.held)) {
    const status = shownStatus(copy, card)
    if (Object.hasOwn(columns, status)) columns[status]?.push(card)
  }
  for (const cards of Object.values(columns)) cards.sort((a, b) => b.number - a.number)
  return columns
}

export function IssuesBoard({
  project,
  tab,
  copy,
  tracked,
  known,
  onMove,
  onOpen,
}: {
  project: string
  tab: IssueTab
  copy: IssuesCopy
  tracked: boolean
  /** Whether the project's source is known: until it is, nothing moves. */
  known: boolean
  onMove: (move: { issueId: string; to: IssueStatusId }) => void
  onOpen: (issueId: string) => void
}) {
  const columns = useMemo(() => cardsByColumn(copy), [copy])
  const shown = boardColumns.filter((column) => inTab(tab, column.id))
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
      style={{ "--issues-columns": shown.length } as CSSProperties}
      readOnly={copy.phase !== "live" || !known}
      onCardMove={(move: KanbanMove) => {
        if (move.toColumn === move.fromColumn) return
        onMove({ issueId: move.cardId, to: move.toColumn as IssueStatusId })
      }}
    >
      {shown.map((column) => {
        const cards = columns[column.id] ?? []
        return (
          <KanbanColumn
            key={column.id}
            columnId={column.id}
            aria-label={column.label}
            className="issues-column"
            data-status={column.id}
          >
            <div className="issues-column-head">
              <span
                className="issues-column-ring"
                data-status={column.id}
                aria-hidden="true"
              />
              <span className="issues-column-name">{column.label}</span>
              <span className="issues-column-count">{cards.length}</span>
            </div>
            <KanbanColumnList
              aria-label={`${column.label} issues`}
              className="issues-column-list"
              accepts={accepts}
              virtualize={{ itemHeight: boardCardHeight, overscan: 6 }}
              cardIds={cards.map((card) => card.issueId)}
              renderCard={(cardId) => {
                const card = Object.hasOwn(copy.held, cardId)
                  ? copy.held[cardId]
                  : undefined
                if (!card) return null
                const pending = Object.hasOwn(copy.pending, cardId)
                return (
                  <KanbanCard
                    cardId={cardId}
                    className="issue-card"
                    aria-label={`#${card.number} ${card.title}`}
                    disabled={!canMove(copy, cardId)}
                    data-issue={card.number}
                    onDoubleClick={() => onOpen(cardId)}
                    onKeyDown={(event) => {
                      // Enter opens the card; Space lifts it. A lifted card's Enter drops it.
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
