import { VirtualTable, type VirtualTableColumn } from "@nessa-ui/react/table"
import type { DashboardSource } from "../../../model/dashboard/dashboard"
import { textOf } from "./row-line"

const rowHeight = 36

function columnsOf(source: DashboardSource): readonly VirtualTableColumn[] {
  const names: string[] = []
  for (const row of source.rows)
    for (const name of Object.keys(row)) if (!names.includes(name)) names.push(name)
  return names.map((name) => ({ key: name, header: headerOf(name) }))
}

function headerOf(name: string): string {
  const words = name
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .toLowerCase()
  return words.charAt(0).toUpperCase() + words.slice(1)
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
