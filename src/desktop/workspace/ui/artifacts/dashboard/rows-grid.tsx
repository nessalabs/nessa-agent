import { VirtualTable, type VirtualTableColumn } from "@nessa-ui/react/table"
import type { DashboardSource } from "../../../model/dashboard/dashboard"
import { textOf } from "./row-line"

const rowHeight = 36

const wide = new Set(["title", "name", "summary", "description"])

function columnsOf(source: DashboardSource): readonly VirtualTableColumn[] {
  const names: string[] = []
  for (const row of source.rows)
    for (const name of Object.keys(row)) if (!names.includes(name)) names.push(name)
  return names.map((name, index) =>
    wide.has(name)
      ? { key: name, header: name, minWidth: "12rem", grow: 3 }
      : index === 0
        ? { key: name, header: name, minWidth: "4rem", grow: 0.5 }
        : { key: name, header: name, minWidth: "6rem" },
  )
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
  return (
    <VirtualTable
      className="dashboard-grid"
      data-rows-grid=""
      columns={columnsOf(source)}
      rows={rows}
      getKey={(index) => index}
      cell={(index, column) => textOf(source.rows[index]?.[column.key]) ?? "–"}
      rowHeight={rowHeight}
      height={Math.min(rows.length, 14) * rowHeight}
      label={label}
    />
  )
}
