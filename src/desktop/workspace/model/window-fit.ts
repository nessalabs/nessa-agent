import { paneLimits } from "../../split-panes/model/pane-layout"
import { columnsFit } from "../../split-panes/model/pane-sizing"

export interface ColumnLimits {
  readonly min: number
  readonly max: number
  readonly windowShare: number
}

export const sidebarLimits: ColumnLimits = { min: 200, max: 320, windowShare: 0.2 }
export const treeSidebarLimits: ColumnLimits = { ...sidebarLimits, windowShare: 0.26 }
export const sessionListLimits: ColumnLimits = { min: 260, max: 420, windowShare: 0.26 }

export function clampColumn(width: number, limits: ColumnLimits): number {
  return Math.min(Math.max(width, limits.min), limits.max)
}

export function columnWidth(
  asked: number,
  limits: ColumnLimits,
  windowWidth: number,
): number {
  return Math.min(
    clampColumn(asked, limits),
    Math.max(limits.min, windowWidth * limits.windowShare),
  )
}

export interface SideColumns {
  readonly sidebarOpen: boolean
  readonly sessionListOpen: boolean
  readonly sidebarWidth: number
  readonly sessionListWidth: number
}

export function foldToFit(
  side: SideColumns,
  windowWidth: number,
  columns: number,
): SideColumns {
  const gutter = paneLimits.gutter
  const outside = 2 * gutter
  const sidebar = side.sidebarOpen ? side.sidebarWidth + gutter : 0
  const list = side.sessionListOpen ? side.sessionListWidth + gutter : 0
  if (columnsFit(columns, windowWidth - outside - sidebar - list)) return side
  const sessionListOpen =
    side.sessionListOpen && columnsFit(columns, windowWidth - outside - list)
  if (!side.sidebarOpen && sessionListOpen === side.sessionListOpen) return side
  return { ...side, sidebarOpen: false, sessionListOpen }
}
