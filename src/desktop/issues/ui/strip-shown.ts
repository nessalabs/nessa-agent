import { selectHeldPages } from "../adapters/store/project-tabs-root"
import { type HeldPages, stripTabs } from "../model/page-panes"
import { selectProjectTabs } from "../adapters/store/issues-store"
import { hasHome } from "../model/space"
import { useIssuesSelector } from "./issues-selector"

type HeldRoot = Parameters<typeof selectHeldPages>[0]

export function isStripless(project: string, tabs: number, parked: number): boolean {
  return tabs <= (hasHome(project) ? 0 : 1) && parked === 0
}

export function useStripShown(project: string | null): boolean {
  return useIssuesSelector((root) => {
    if (project === null) return false
    const { tabs } = selectProjectTabs(root, project)
    const drawn = stripTabs(tabs, selectHeldPages(root as unknown as HeldRoot)).length
    const parked = root.issues.places.parking.parked.filter(
      (each) => each.project === project,
    ).length
    return !isStripless(project, drawn, parked)
  })
}

export function useHeldPages(): HeldPages {
  return useIssuesSelector((root) => selectHeldPages(root as unknown as HeldRoot))
}
