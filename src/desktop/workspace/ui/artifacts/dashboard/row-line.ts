import type { Cell, Row } from "../../../model/dashboard/dashboard"

export interface RowLine {
  readonly id: string
  readonly text: string
  readonly state: string | undefined
  readonly tags: readonly string[]
}

export function textOf(cell: Cell | undefined): string | undefined {
  if (cell === undefined || cell === null) return undefined
  return Array.isArray(cell) ? cell.join(", ") : String(cell)
}

export function rowLine(row: Row | undefined, index: number): RowLine {
  const fields = row ?? {}
  const tags = fields.labels
  return {
    id: textOf(fields.number ?? fields.id) ?? String(index + 1),
    text:
      textOf(fields.title ?? fields.name) ??
      Object.entries(fields)
        .map(([name, cell]) => `${name}: ${textOf(cell) ?? "–"}`)
        .join(" · "),
    state: textOf(fields.state),
    tags: Array.isArray(tags) ? tags : [],
  }
}
