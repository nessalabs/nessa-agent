import { gridOf } from "../../../split-panes"
import { paneLimits } from "../../../split-panes/model/pane-layout"
import type { PaneRoom } from "../../../split-panes/model/pane-sizing"

let painted: PaneRoom | undefined
let watched: HTMLElement | undefined
let watcher: ResizeObserver | undefined

export function paintedRoom(): PaneRoom | undefined {
  return painted
}

function roomOf(grid: HTMLElement): PaneRoom {
  const root = grid.closest<HTMLElement>("[data-workspace]")
  const sidebar =
    root?.dataset.sidebar === "open"
      ? root.querySelector<HTMLElement>(".workspace-sidebar")
      : null
  return {
    width: grid.offsetWidth,
    height: grid.offsetHeight,
    spare: sidebar ? sidebar.offsetWidth + paneLimits.gutter : 0,
  }
}

function watch(grid: HTMLElement) {
  if (watched === grid || typeof ResizeObserver === "undefined") return
  watcher?.disconnect()
  watched = grid
  watcher = new ResizeObserver(() => {
    painted = roomOf(grid)
  })
  watcher.observe(grid)
  const sidebar = grid.closest("[data-workspace]")?.querySelector(".workspace-sidebar")
  if (sidebar) watcher.observe(sidebar)
}

export function measureWorkspace(page: ParentNode = document): PaneRoom | undefined {
  const grid = gridOf(page)
  if (!grid) return undefined
  const room = roomOf(grid)
  painted = room
  watch(grid)
  return room
}
