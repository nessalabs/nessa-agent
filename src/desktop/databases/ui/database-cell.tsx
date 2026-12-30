import { DesktopIcon } from "../../ui/icons"
import type { Cell, Column, Table } from "../model/database"

export type Follow = (to: Table, column: string, value: string) => void

export const isLinked = ({ pointsTo }: Column, { text, isCut }: Cell) =>
  pointsTo !== undefined && text !== undefined && !isCut

export function CellText({ cell: { text, isCut } }: { cell: Cell }) {
  if (text === undefined) return <span className="database-null">null</span>
  return (
    <>
      {text}
      {isCut ? "…" : null}
    </>
  )
}

export function FollowButton({
  column: { pointsTo },
  cell: { text },
  onFollow,
  words,
}: {
  column: Column
  cell: Cell
  onFollow: Follow
  words?: boolean
}) {
  if (!pointsTo || text === undefined) return null
  const { table, schema, column } = pointsTo
  const label = `Open ${table} ${text}`
  return (
    <button
      type="button"
      className="database-follow"
      aria-label={label}
      title={label}
      {...(words ? {} : { tabIndex: -1 })}
      onClick={(event) => {
        event.stopPropagation()
        onFollow(
          { name: table, ...(schema === undefined ? {} : { schema }) },
          column,
          text,
        )
      }}
    >
      {words ? text : null}
      <DesktopIcon name="chevronRight" />
    </button>
  )
}
