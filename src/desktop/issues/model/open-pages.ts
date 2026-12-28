import type { OpenTab } from "../../browser/model/told-pages"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../workspace/model/gateway-id"
import type { Parking } from "./parked-tabs"
import type { BrowserTab, ProjectTabs } from "./project-tabs"
import { projectOfPlace, type AppProjects } from "./space"

export interface TabPlaces {
  readonly projects: Readonly<Record<string, ProjectTabs>>
  readonly parking: Parking
  readonly appProjects: AppProjects
}

export interface OpenPage {
  readonly place: string
  readonly tab: BrowserTab
  readonly parkedKey?: string
}

export function openPagesIn({
  projects,
  parking,
}: Pick<TabPlaces, "projects" | "parking">): readonly OpenPage[] {
  return [
    ...Object.entries(projects).flatMap(([place, { tabs }]) =>
      tabs.flatMap((tab) => (tab.kind === "browser" ? [{ place, tab }] : [])),
    ),
    ...parking.parked.flatMap(({ key, project, tab }) =>
      tab.kind === "browser" ? [{ place: project, tab, parkedKey: key }] : [],
    ),
  ]
}

export function tabsOpenInProjects(places: TabPlaces): readonly OpenTab[] {
  const found: OpenTab[] = []
  for (const { place, tab } of openPagesIn(places)) {
    if (tab.private === true || tab.url === "") continue
    const project = projectOfPlace(place, places.appProjects)
    if (project === null) continue
    const { gatewayId, rawId } = parseQualifiedId(project)
    if (gatewayId !== LOCAL_GATEWAY_ID) continue
    found.push({
      key: `${place}/${tab.id}`,
      project: rawId,
      url: tab.url,
      title: tab.title ?? "",
    })
  }
  return found
}
