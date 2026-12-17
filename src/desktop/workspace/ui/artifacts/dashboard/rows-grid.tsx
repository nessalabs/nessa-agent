import { VirtualTable, type VirtualTableColumn } from "@nessa-ui/react/table"
import type { DashboardSource } from "../../../model/dashboard/dashboard"
import { textOf } from "./row-line"

const rowHeight = 36

const sampled = 200

function columnsOf(source: DashboardSource): readonly VirtualTableColumn[] {
  const longest = new Map<string, number>()
  source.rows.forEach((row, index) => {
    for (const name of Object.keys(row)) {
      const length = index < sampled ? (textOf(row[name]) ?? "").length : 0
      longest.set(name, Math.max(longest.get(name) ?? name.length, length))
    }
  })
  return [...longest].map(([name, length]) => ({
    key: name,
    header: name,
    minWidth: `calc(${length > 16 ? 6 : Math.min(length, 10)}ch + 1.5rem)`,
    grow: Math.min(length, 40),
  }))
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
