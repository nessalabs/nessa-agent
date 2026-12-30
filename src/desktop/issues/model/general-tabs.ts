import { isLoopback } from "../../browser/browser-forwards"
import { parseRemoteQualifiedId } from "../../workspace/model/gateway-id"
import type { Parking } from "./parked-tabs"
import type { BrowserTab, ProjectTabs } from "./project-tabs"
import type { WaitingTab } from "./waiting-tabs"

const generalPrefix = "~general"

export function generalSpaceOf(id: string): string {
  return `${generalPrefix}/${id}`
}

export function isGeneral(project: string): boolean {
  return project.startsWith(`${generalPrefix}/`)
}

const emptySpaces: readonly string[] = []

export function spacesOf(
  projects: Readonly<Record<string, ProjectTabs>>,
  parking: Parking,
): readonly string[] {
  const parkedIn = new Set(parking.parked.map((each) => each.project))
  const spaces = Object.keys(projects).filter(
    (project) =>
      isGeneral(project) &&
      ((projects[project]?.tabs.length ?? 0) > 0 || parkedIn.has(project)),
  )
  return spaces.length > 0 ? spaces : emptySpaces
}

export function waitingSpacesOf(waiting: readonly WaitingTab[]): readonly string[] {
  return waiting.map(({ place }) => place).filter(isGeneral)
}

export function cloudAddressOf(page: BrowserTab): string | null {
  if (page.cloud !== undefined) return page.cloud
  const remote = page.origin !== undefined && parseRemoteQualifiedId(page.origin) !== null
  return remote && isLoopback(page.url) ? page.url : null
}

export function lonePage(tabs: ProjectTabs | undefined): BrowserTab | null {
  const only = tabs?.tabs.length === 1 ? tabs.tabs[0] : undefined
  return only?.kind === "browser" && only.url !== "" ? only : null
}
