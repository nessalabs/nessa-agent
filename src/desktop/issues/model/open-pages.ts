import type { OpenTab } from "../../browser/model/told-pages"
import { LOCAL_GATEWAY_ID, parseQualifiedId } from "../../workspace/model/gateway-id"
import type { Parking } from "./parked-tabs"
import type { ProjectTab, ProjectTabs } from "./project-tabs"
import { projectOfPlace, type AppProjects } from "./space"

export interface TabPlaces {
  readonly projects: Readonly<Record<string, ProjectTabs>>
  readonly parking: Parking
  readonly appProjects: AppProjects
}

export function tabsOpenInProjects(places: TabPlaces): readonly OpenTab[] {
  const found: OpenTab[] = []
  const add = (place: string, tab: ProjectTab) => {
    if (tab.kind !== "browser" || tab.private === true || tab.url === "") return
    const project = projectOfPlace(place, places.appProjects)
    if (project === null) return
    const { gatewayId, rawId } = parseQualifiedId(project)
    if (gatewayId !== LOCAL_GATEWAY_ID) return
    found.push({
      key: `${place}/${tab.id}`,
      project: rawId,
      url: tab.url,
      title: tab.title ?? "",
    })
  }
  for (const [place, { tabs }] of Object.entries(places.projects))
    for (const tab of tabs) add(place, tab)
  for (const { project, tab } of places.parking.parked) add(project, tab)
  return found
}
