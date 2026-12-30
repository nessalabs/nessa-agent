import { useRef, useState } from "react"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
  TableSortButton,
} from "@nessa-ui/react/table"
import type { Order, Rows } from "../model/database"
import { isNumber } from "../model/database-words"
import { CellText, FollowButton, isLinked, type Follow } from "./database-cell"

const nextOrder = (column: string, order: Order | undefined): Order | undefined => {
  if (order?.column !== column) return { column, isDown: false }
  return order.isDown ? undefined : { column, isDown: true }
}

export function DatabaseRows({
  rows: { columns, items },
  label,
  order,
  onOrder,
  opened,
  onOpen,
  onFollow,
}: {
  rows: Rows
  label: string
  order: Order | undefined
  onOrder: ((order: Order | undefined) => void) | undefined
  opened: number | undefined
  onOpen: (at: number) => void
  onFollow: Follow
}) {
  const [reached, setReached] = useState(0)
  const body = useRef<HTMLTableSectionElement>(null)
  const stop = Math.min(reached, items.length - 1)
  const go = (to: number) => {
    const at = Math.max(0, Math.min(items.length - 1, to))
    setReached(at)
    body.current?.rows[at]?.focus()
  }
  return (
    <Table containerClassName="database-scroll" containerLabel={label} aria-label={label}>
      <TableHeader sticky>
        <tr>
          {columns.map((column, index) => {
            const { name, kind } = column
            const direction =
              order?.column !== name
                ? undefined
                : order.isDown
                  ? "descending"
                  : "ascending"
            return (
              <TableHead
                key={`${index} ${name}`}
                aria-sort={onOrder ? (direction ?? "none") : undefined}
                data-number={isNumber(column) || undefined}
                title={kind}
              >
                {onOrder ? (
                  <TableSortButton
                    {...(direction ? { direction } : {})}
                    onClick={() => onOrder(nextOrder(name, order))}
                  >
                    {name}
                  </TableSortButton>
                ) : (
                  name
                )}
              </TableHead>
            )
          })}
        </tr>
      </TableHeader>
      <TableBody ref={body}>
        {items.map((row, at) => (
          <TableRow
            key={at}
            tabIndex={at === stop ? 0 : -1}
            aria-label={`Row ${at + 1}`}
            data-state={at === opened ? "selected" : undefined}
            onFocus={() => setReached(at)}
            onClick={() => onOpen(at)}
            onKeyDown={(event) => {
              if (event.target !== event.currentTarget) return
              const to = {
                ArrowDown: at + 1,
                ArrowUp: at - 1,
                Home: 0,
                End: items.length - 1,
              }[event.key]
              if (to !== undefined) go(to)
              else if (event.key === "Enter" || event.key === " ") onOpen(at)
              else return
              event.preventDefault()
            }}
          >
            {row.map((cell, index) => {
              const column = columns[index]
              return column ? (
                <TableCell key={index} data-number={isNumber(column) || undefined}>
                  <span className="database-cell">
                    <span>
                      <CellText cell={cell} />
                    </span>
                    {isLinked(column, cell) ? (
                      <FollowButton column={column} cell={cell} onFollow={onFollow} />
                    ) : null}
                  </span>
                </TableCell>
              ) : null
            })}
          </TableRow>
        ))}
      </TableBody>
    </Table>
  )
}
