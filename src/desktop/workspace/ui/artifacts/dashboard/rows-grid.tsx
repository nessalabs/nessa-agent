import type { CSSProperties } from "react"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import type { DashboardSource } from "../../../model/dashboard/dashboard"
import { textOf } from "./row-line"

const rowHeight = 32
const mostColumns = 8

function columnsOf(source: DashboardSource): readonly string[] {
  const names: string[] = []
  for (const row of source.rows)
    for (const name of Object.keys(row))
      if (!names.includes(name) && names.length < mostColumns) names.push(name)
  return names
}

export function RowsGrid({
  source,
  rows,
  label,
}: {
  source: DashboardSource
  rows: readonly number[]
  label: string
}) {
  const columns = columnsOf(source)
  const style = {
    "--dashboard-grid-columns": columns
      .map((name) =>
        name === "title" || name === "name" ? "minmax(12rem, 3fr)" : "minmax(5rem, 1fr)",
      )
      .join(" "),
  } as CSSProperties
  return (
    <div
      className="dashboard-grid"
      style={style}
      role="table"
      aria-label={label}
      data-rows-grid=""
    >
      <div className="dashboard-grid-row dashboard-grid-head" role="row">
        {columns.map((name) => (
          <span key={name} role="columnheader">
            {name}
          </span>
        ))}
      </div>
      <VirtualList
        items={rows}
        getKey={(index) => index}
        rowHeight={rowHeight}
        height={Math.min(rows.length, 14) * rowHeight}
        className="dashboard-grid-body"
      >
        {(index) => (
          <div className="dashboard-grid-row" role="row">
            {columns.map((name) => (
              <span key={name} role="cell">
                {textOf(source.rows[index]?.[name]) ?? "–"}
              </span>
            ))}
          </div>
        )}
      </VirtualList>
    </div>
  )
}
