export type PaneKey = number

export interface Pane {
  readonly key: PaneKey
  readonly item: string
  readonly share: number
}

export interface Column {
  readonly key: number
  readonly share: number
  readonly panes: readonly Pane[]
}

export interface PaneLayout {
  readonly columns: readonly Column[]
  readonly focused: PaneKey
  readonly nextKey: number
}

export type Side = "left" | "right" | "top" | "bottom"
export type Zone = Side | "center"
export type Direction = "left" | "right" | "up" | "down"

export const paneLimits = {
  maxPanes: 4,
  maxColumns: 3,
  minWidth: 300,
  minHeight: 220,
  quietComposerBelow: 420,
  gutter: 8,
} as const

export const isHorizontal = (side: Side): side is "left" | "right" =>
  side === "left" || side === "right"

export function singlePane(item: string): PaneLayout {
  return {
    columns: [{ key: 0, share: 1, panes: [{ key: 1, item, share: 1 }] }],
    focused: 1,
    nextKey: 2,
  }
}

export function panesOf(layout: PaneLayout): readonly Pane[] {
  return layout.columns.flatMap((column) => column.panes)
}

export function paneCount(layout: PaneLayout): number {
  return layout.columns.reduce((count, column) => count + column.panes.length, 0)
}

export function isFull(layout: PaneLayout): boolean {
  return paneCount(layout) >= paneLimits.maxPanes
}

export function locate(
  layout: PaneLayout,
  key: PaneKey,
): { column: number; row: number } | null {
  for (let column = 0; column < layout.columns.length; column++) {
    const row = layout.columns[column].panes.findIndex((pane) => pane.key === key)
    if (row >= 0) return { column, row }
  }
  return null
}

export function paneByKey(layout: PaneLayout, key: PaneKey): Pane | undefined {
  return panesOf(layout).find((pane) => pane.key === key)
}

export function paneShowing(layout: PaneLayout, item: string): Pane | undefined {
  return panesOf(layout).find((pane) => pane.item === item)
}

export function focusedPane(layout: PaneLayout): Pane {
  return paneByKey(layout, layout.focused) ?? panesOf(layout)[0]
}

export function focusPane(layout: PaneLayout, key: PaneKey): PaneLayout {
  if (layout.focused === key || !locate(layout, key)) return layout
  return { ...layout, focused: key }
}

function mapPanes(layout: PaneLayout, change: (pane: Pane) => Pane): PaneLayout {
  let changed = false
  const columns = layout.columns.map((column) => {
    let columnChanged = false
    const panes = column.panes.map((pane) => {
      const next = change(pane)
      if (next !== pane) columnChanged = true
      return next
    })
    if (!columnChanged) return column
    changed = true
    return { ...column, panes }
  })
  return changed ? { ...layout, columns } : layout
}

export function showInPane(layout: PaneLayout, key: PaneKey, item: string): PaneLayout {
  const existing = paneShowing(layout, item)
  if (existing) return focusPane(layout, existing.key)
  if (!locate(layout, key)) return layout
  const shown = mapPanes(layout, (pane) => (pane.key === key ? { ...pane, item } : pane))
  return focusPane(shown, key)
}

export function replaceItem(layout: PaneLayout, from: string, to: string): PaneLayout {
  if (from === to || !paneShowing(layout, from) || paneShowing(layout, to)) return layout
  return mapPanes(layout, (pane) => (pane.item === from ? { ...pane, item: to } : pane))
}

export function removePane(layout: PaneLayout, key: PaneKey): PaneLayout {
  const at = locate(layout, key)
  if (!at || paneCount(layout) === 1) return layout
  const order = panesOf(layout)
  const index = order.findIndex((pane) => pane.key === key)
  const heir = order[index + 1] ?? order[index - 1]
  const column = layout.columns[at.column]
  let columns: Column[]
  if (column.panes.length === 1) {
    const rest = layout.columns.filter((_, i) => i !== at.column)
    const taker = Math.min(at.column, rest.length - 1)
    columns = rest.map((other, i) =>
      i === taker ? { ...other, share: other.share + column.share } : other,
    )
  } else {
    const freed = column.panes[at.row].share
    const panes = column.panes.filter((_, i) => i !== at.row)
    const taker = Math.min(at.row, panes.length - 1)
    columns = layout.columns.map((other, i) =>
      i !== at.column
        ? other
        : {
            ...other,
            panes: panes.map((pane, j) =>
              j === taker ? { ...pane, share: pane.share + freed } : pane,
            ),
          },
    )
  }
  return {
    ...layout,
    columns,
    focused: layout.focused === key ? heir.key : layout.focused,
  }
}

function insertPane(
  layout: PaneLayout,
  target: PaneKey,
  side: Side,
  pane: { key?: PaneKey; item: string },
): PaneLayout {
  const at = locate(layout, target)
  if (!at) return layout
  if (pane.key === undefined && isFull(layout)) return layout
  if (isHorizontal(side) && layout.columns.length >= paneLimits.maxColumns) return layout
  let nextKey = layout.nextKey
  const key = pane.key ?? nextKey++
  if (isHorizontal(side)) {
    const half = layout.columns[at.column].share / 2
    const column: Column = {
      key: nextKey++,
      share: half,
      panes: [{ key, item: pane.item, share: 1 }],
    }
    const halved = layout.columns.map((other, i) =>
      i === at.column ? { ...other, share: half } : other,
    )
    const index = side === "right" ? at.column + 1 : at.column
    return {
      columns: [...halved.slice(0, index), column, ...halved.slice(index)],
      focused: key,
      nextKey,
    }
  }
  const column = layout.columns[at.column]
  const half = column.panes[at.row].share / 2
  const halved = column.panes.map((other, j) =>
    j === at.row ? { ...other, share: half } : other,
  )
  const index = side === "bottom" ? at.row + 1 : at.row
  const panes = [
    ...halved.slice(0, index),
    { key, item: pane.item, share: half },
    ...halved.slice(index),
  ]
  return {
    columns: layout.columns.map((other, i) =>
      i === at.column ? { ...other, panes } : other,
    ),
    focused: key,
    nextKey,
  }
}

export function splitPane(
  layout: PaneLayout,
  target: PaneKey,
  side: Side,
  item: string,
): PaneLayout {
  if (paneShowing(layout, item)) return layout
  return insertPane(layout, target, side, { item })
}

export function swapPanes(layout: PaneLayout, a: PaneKey, b: PaneKey): PaneLayout {
  const first = locate(layout, a)
  const second = locate(layout, b)
  if (!first || !second || a === b) return layout
  const paneA = layout.columns[first.column].panes[first.row]
  const paneB = layout.columns[second.column].panes[second.row]
  return mapPanes(layout, (pane) =>
    pane.key === a
      ? { ...paneB, share: pane.share }
      : pane.key === b
        ? { ...paneA, share: pane.share }
        : pane,
  )
}

export function movePane(
  layout: PaneLayout,
  key: PaneKey,
  target: PaneKey,
  zone: Zone,
): PaneLayout {
  if (key === target) return layout
  const at = locate(layout, key)
  if (!at || !locate(layout, target)) return layout
  if (zone === "center") return focusPane(swapPanes(layout, key, target), key)
  const pane = layout.columns[at.column].panes[at.row]
  const without = removePane(layout, key)
  const placed = insertPane(without, target, zone, pane)
  return placed === without ? layout : placed
}

export function nudgePane(
  layout: PaneLayout,
  key: PaneKey,
  direction: Direction,
): PaneLayout {
  const at = locate(layout, key)
  if (!at) return layout
  const column = layout.columns[at.column]
  if (direction === "up" || direction === "down") {
    const neighbour = column.panes[at.row + (direction === "up" ? -1 : 1)]
    return neighbour ? focusPane(swapPanes(layout, key, neighbour.key), key) : layout
  }
  const beside = layout.columns[at.column + (direction === "left" ? -1 : 1)]
  if (beside) {
    const neighbour = beside.panes[Math.min(at.row, beside.panes.length - 1)]
    return focusPane(swapPanes(layout, key, neighbour.key), key)
  }
  const sibling = column.panes.find((pane) => pane.key !== key)
  if (!sibling) return layout
  return movePane(layout, key, sibling.key, direction)
}

export function equalizePanes(layout: PaneLayout): PaneLayout {
  const even = layout.columns.every(
    (column) => column.share === 1 && column.panes.every((pane) => pane.share === 1),
  )
  if (even) return layout
  return {
    ...layout,
    columns: layout.columns.map((column) => ({
      ...column,
      share: 1,
      panes: column.panes.map((pane) => ({ ...pane, share: 1 })),
    })),
  }
}

export function layoutShape(layout: PaneLayout): string {
  return layout.columns
    .map((column) => `${column.key}:${column.panes.map((pane) => pane.key).join(",")}`)
    .join("|")
}
