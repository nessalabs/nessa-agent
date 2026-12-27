export interface SideColumn {
  readonly open: boolean
  readonly folded: boolean
}

export function drawn(column: SideColumn): boolean {
  return column.open && !column.folded
}

export function chosen(column: SideColumn, open: boolean = !drawn(column)): SideColumn {
  return column.open === open && !column.folded ? column : { open, folded: false }
}

export function fitted(column: SideColumn, room: boolean): SideColumn {
  const folded = column.open && !room
  return folded === column.folded ? column : { ...column, folded }
}

export const collapseSnap = 40

export function draggedEdge(
  from: number | null,
  delta: number,
  { min, max }: { min: number; max: number },
): { open: boolean; width: number } {
  if (from === null) return { open: delta >= collapseSnap, width: min }
  const width = from + delta
  if (width < min - collapseSnap) return { open: false, width: min }
  return { open: true, width: Math.min(Math.max(width, min), max) }
}
