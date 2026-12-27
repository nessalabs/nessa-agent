import { mayHaveSidebarRow } from "../../installed-apps/model/app-views"
import { useContext, useMemo } from "react"
import { appName } from "../../installed-apps/model/app-name"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectProjects } from "../../workspace/adapters/store/selectors"
import type { Channel } from "../../workspace/model/workspace-index"
import { appProjectsOf, ownProjects } from "../model/app-places"
import { selectAppProjects } from "../adapters/store/places-slice"
import { useIssuesSelector } from "./issues-selector"

export function useOwnProjects(): readonly Channel[] {
  const projects = useWorkspaceSelector(selectProjects)
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const apps = useIssuesSelector(selectAppProjects)
  return useMemo(() => ownProjects(projects, apps, sessions), [projects, apps, sessions])
}

export interface AsideApp {
  readonly appId: string
  readonly project: string
  readonly name: string
  readonly mayPin: boolean
}

export function useAsideApps(): readonly AsideApp[] {
  const { listing } = useContext(InstalledAppsContext)
  return useMemo(
    () =>
      listing.kind === "ready"
        ? appProjectsOf(listing.apps.filter((app) => app.mountedSidebar !== true))
            .filter((app) => app.keepsChats)
            .map(({ appId, project }) => ({
              appId,
              project,
              name: appName(appId),
              mayPin: listing.apps.some(
                (app) => app.pluginId === appId && mayHaveSidebarRow(app),
              ),
            }))
        : [],
    [listing],
  )
}
