import { selectHeldPages } from "../adapters/store/project-tabs-root"
import { type HeldPages, stripIds, stripTabs } from "../model/page-panes"
import { selectProjectTabs } from "../adapters/store/issues-store"
import { selectKeepsChats } from "../adapters/store/places-slice"
import { hasHome } from "../model/space"
import type { ProjectTab } from "../model/project-tabs"
import { type WithIssues, useIssuesSelector } from "./issues-selector"

type HeldRoot = Parameters<typeof selectHeldPages>[0]

export function isStripless(
  project: string,
  tabs: number,
  parked: number,
  keepsChats: boolean,
): boolean {
  return !keepsChats && tabs <= (hasHome(project) ? 0 : 1) && parked === 0
}

function drawnStrip(root: WithIssues, project: string): readonly ProjectTab[] | null {
  const { tabs } = selectProjectTabs(root, project)
  const drawn = stripTabs(tabs, selectHeldPages(root as unknown as HeldRoot))
  const parked = root.issues.places.parking.parked.filter(
    (each) => each.project === project,
  ).length
  const keepsChats = selectKeepsChats(root, project)
  return isStripless(project, drawn.length, parked, keepsChats) ? null : drawn
}

export function useStripShown(project: string | null): boolean {
  return useIssuesSelector(
    (root) => project !== null && drawnStrip(root, project) !== null,
  )
}

export function stripShown(root: WithIssues, project: string): readonly string[] {
  return stripIds(hasHome(project), drawnStrip(root, project) ?? [])
}

export function useHeldPages(): HeldPages {
  return useIssuesSelector((root) => selectHeldPages(root as unknown as HeldRoot))
}
