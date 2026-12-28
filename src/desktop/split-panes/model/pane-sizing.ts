import {
  paneLimits,
  type Column,
  type Pane,
  type PaneKey,
  type PaneLayout,
} from "./pane-layout"

export interface PanePlacement {
  readonly key: PaneKey
  readonly item: string
  readonly x: number
  readonly width: number
  readonly column: number
  readonly columns: number
  readonly y: number
  readonly height: number
  readonly row: number
  readonly rows: number
  readonly corner: boolean
}

export type PaneEdge =
  | { readonly axis: "x"; readonly column: number }
  | { readonly axis: "y"; readonly column: number; readonly row: number }

export interface EdgePlacement {
  readonly id: string
  readonly edge: PaneEdge
  readonly before: PaneKey
  readonly after: PaneKey
  readonly leading: number
  readonly x: number
  readonly width: number
  readonly column: number
  readonly columns: number
  readonly y: number
  readonly row: number
  readonly rows: number
}

const total = (items: readonly { share: number }[]) =>
  items.reduce((sum, item) => sum + item.share, 0)

export interface PaneBox {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

export function paneBox(
  placement: PanePlacement,
  grid: Pick<PaneBox, "left" | "top" | "width" | "height">,
  gutter = paneLimits.gutter,
): PaneBox {
  const width = grid.width - (placement.columns - 1) * gutter
  const height = grid.height - (placement.rows - 1) * gutter
  return {
    left: grid.left + width * placement.x + placement.column * gutter,
    top: grid.top + height * placement.y + placement.row * gutter,
    width: width * placement.width,
    height: height * placement.height,
  }
}

export function placements(columns: PaneLayout["columns"]): {
  panes: PanePlacement[]
  edges: EdgePlacement[]
} {
  const width = total(columns)
  const panes: PanePlacement[] = []
  const edges: EdgePlacement[] = []
  let x = 0
  columns.forEach((column: Column, c) => {
    const w = column.share / width
    const height = total(column.panes)
    let y = 0
    column.panes.forEach((pane: Pane, r) => {
      const h = pane.share / height
      panes.push({
        key: pane.key,
        item: pane.item,
        x,
        width: w,
        column: c,
        columns: columns.length,
        y,
        height: h,
        row: r,
        rows: column.panes.length,
        corner: c === 0 && r === 0,
      })
      y += h
      if (r < column.panes.length - 1)
        edges.push({
          id: `row-${column.key}-${pane.key}`,
          edge: { axis: "y", column: c, row: r },
          before: pane.key,
          after: column.panes[r + 1].key,
          leading: pane.share / (pane.share + column.panes[r + 1].share),
          x,
          width: w,
          column: c,
          columns: columns.length,
          y,
          row: r,
          rows: column.panes.length,
        })
    })
    x += w
    if (c < columns.length - 1)
      edges.push({
        id: `column-${column.key}`,
        edge: { axis: "x", column: c },
        before: column.panes[0].key,
        after: columns[c + 1].panes[0].key,
        leading: column.share / (column.share + columns[c + 1].share),
        x,
        width: 0,
        column: c,
        columns: columns.length,
        y: 0,
        row: 0,
        rows: 1,
      })
  })
  return { panes, edges }
}

export interface PaneRoom {
  readonly width: number
  readonly height: number
  readonly spare: number
}

const slack = 0.5

function roomFor(count: number, min: number): number {
  return count * min + (count - 1) * paneLimits.gutter
}

export function columnsFit(count: number, width: number): boolean {
  return roomFor(count, paneLimits.minWidth) <= width + slack
}

function sharesFitted(
  shares: readonly number[],
  size: number,
  min: number,
): readonly number[] | null {
  if (roomFor(shares.length, min) > size + slack) return null
  const available = size - (shares.length - 1) * paneLimits.gutter
  const total = shares.reduce((sum, share) => sum + share, 0)
  if (shares.every((share) => (available * share) / total >= min - slack)) return shares
  const raised = new Set<number>()
  for (;;) {
    const rest = available - raised.size * min
    const free = shares.flatMap((share, index) => (raised.has(index) ? [] : [share]))
    const freeTotal = free.reduce((sum, share) => sum + share, 0)
    const below = shares.flatMap((share, index) =>
      !raised.has(index) && (rest * share) / freeTotal < min ? [index] : [],
    )
    if (below.length === 0)
      return shares.map((share, index) =>
        raised.has(index) ? min / available : (rest * share) / freeTotal / available,
      )
    below.forEach((index) => raised.add(index))
  }
}

export function fitted(
  layout: PaneLayout,
  room: { readonly width: number; readonly height: number },
): PaneLayout | null {
  const widths = sharesFitted(
    layout.columns.map((column) => column.share),
    room.width,
    paneLimits.minWidth,
  )
  if (!widths) return null
  let changed = false
  const columns: Column[] = []
  for (const [index, column] of layout.columns.entries()) {
    const heights = sharesFitted(
      column.panes.map((pane) => pane.share),
      room.height,
      paneLimits.minHeight,
    )
    if (!heights) return null
    const share = widths[index]
    const panesChanged = column.panes.some((pane, row) => heights[row] !== pane.share)
    if (share === column.share && !panesChanged) {
      columns.push(column)
      continue
    }
    changed = true
    columns.push({
      ...column,
      share,
      panes: panesChanged
        ? column.panes.map((pane, row) => ({ ...pane, share: heights[row] }))
        : column.panes,
    })
  }
  return changed ? { ...layout, columns } : layout
}

function sameGrid(a: PaneLayout, b: PaneLayout): boolean {
  return (
    a.columns.length === b.columns.length &&
    a.columns.every(
      (column, index) => column.panes.length === b.columns[index].panes.length,
    )
  )
}

export interface Arranged {
  readonly layout: PaneLayout
  readonly takesSpare: boolean
}

export function arrange(
  before: PaneLayout,
  candidate: PaneLayout,
  room: PaneRoom | undefined,
): Arranged | null {
  if (candidate === before) return null
  if (sameGrid(before, candidate)) return { layout: candidate, takesSpare: false }
  if (!room) return null
  const here = fitted(candidate, room)
  if (here) return { layout: here, takesSpare: false }
  if (room.spare <= 0) return null
  const widened = fitted(candidate, {
    width: room.width + room.spare,
    height: room.height,
  })
  return widened ? { layout: widened, takesSpare: true } : null
}

export function edgeSides(
  layout: PaneLayout,
  edge: PaneEdge,
  room: { readonly width: number; readonly height: number },
): { before: number; after: number } | null {
  const sizes = (shares: readonly number[], size: number) => {
    const available = size - (shares.length - 1) * paneLimits.gutter
    const total = shares.reduce((sum, share) => sum + share, 0)
    return shares.map((share) => (available * share) / total)
  }
  if (edge.axis === "x") {
    const widths = sizes(
      layout.columns.map((column) => column.share),
      room.width,
    )
    const [before, after] = [widths[edge.column], widths[edge.column + 1]]
    return before === undefined || after === undefined ? null : { before, after }
  }
  const column = layout.columns[edge.column]
  if (!column) return null
  const heights = sizes(
    column.panes.map((pane) => pane.share),
    room.height,
  )
  const [before, after] = [heights[edge.row], heights[edge.row + 1]]
  return before === undefined || after === undefined ? null : { before, after }
}

export function resizeEdge(
  layout: PaneLayout,
  edge: PaneEdge,
  fraction: number,
  pair: number,
): PaneLayout {
  const min = edge.axis === "x" ? paneLimits.minWidth : paneLimits.minHeight
  const lowest = pair > 0 ? Math.min(0.5, min / pair) : 0.5
  const leading = Math.min(Math.max(fraction, lowest), 1 - lowest)
  if (edge.axis === "x") {
    const first = layout.columns[edge.column]
    const second = layout.columns[edge.column + 1]
    if (!first || !second) return layout
    const both = first.share + second.share
    return {
      ...layout,
      columns: layout.columns.map((column, i) =>
        i === edge.column
          ? { ...column, share: both * leading }
          : i === edge.column + 1
            ? { ...column, share: both * (1 - leading) }
            : column,
      ),
    }
  }
  const column = layout.columns[edge.column]
  const first = column?.panes[edge.row]
  const second = column?.panes[edge.row + 1]
  if (!column || !first || !second) return layout
  const both = first.share + second.share
  return {
    ...layout,
    columns: layout.columns.map((other, i) =>
      i !== edge.column
        ? other
        : {
            ...other,
            panes: other.panes.map((pane, j) =>
              j === edge.row
                ? { ...pane, share: both * leading }
                : j === edge.row + 1
                  ? { ...pane, share: both * (1 - leading) }
                  : pane,
            ),
          },
    ),
  }
}
