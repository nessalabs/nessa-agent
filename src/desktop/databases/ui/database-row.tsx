import { IconButton } from "../../ui/icon-button"
import type { Cell, Column } from "../model/database"
import { CellText, FollowButton, isLinked, type Follow } from "./database-cell"

export function DatabaseRow({
  title,
  columns,
  row,
  onFollow,
  onClose,
}: {
  title: string
  columns: readonly Column[]
  row: readonly Cell[]
  onFollow: Follow
  onClose: () => void
}) {
  return (
    <aside
      className="database-row"
      aria-label={`One row of ${title}`}
      data-escape-cancels=""
      onKeyDown={(event) => {
        if (event.key === "Escape") onClose()
      }}
    >
      <header>
        <h3>{title}</h3>
        <IconButton icon="close" label="Close" autoFocus onClick={onClose} />
      </header>
      <dl>
        {row.map((cell, index) => {
          const column = columns[index]
          return column ? (
            <div key={index}>
              <dt>{column.name}</dt>
              <dd>
                {isLinked(column, cell) ? (
                  <FollowButton column={column} cell={cell} onFollow={onFollow} words />
                ) : (
                  <CellText cell={cell} />
                )}
                {cell.isCut ? (
                  <span className="database-note">There is more than shown here.</span>
                ) : null}
              </dd>
            </div>
          ) : null
        })}
      </dl>
    </aside>
  )
}
