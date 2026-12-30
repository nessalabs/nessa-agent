import type { AppProject, AppProjects } from "./space"

export interface PlacedApp {
  readonly pluginId: string
  readonly mountedSidebar?: boolean
}

export interface SetUpApp {
  readonly pluginId: string
  readonly keepsSessions?: boolean
  readonly setup?: { readonly projectId?: string }
}

export function appProjectsOf(apps: readonly SetUpApp[]): readonly AppProject[] {
  return apps.flatMap(({ pluginId, keepsSessions, setup }) =>
    setup?.projectId === undefined
      ? []
      : [
          {
            appId: pluginId,
            project: setup.projectId,
            keepsChats: keepsSessions === true,
          },
        ],
  )
}

export interface HeldPlace {
  readonly appId: string
  readonly tabs: number
  readonly shown?: boolean
}

export function listedApps<A extends PlacedApp>(
  apps: readonly A[],
  held: readonly HeldPlace[],
): readonly A[] {
  const open = new Set(
    held.filter(({ tabs, shown }) => tabs > 0 || shown).map(({ appId }) => appId),
  )
  return apps.filter((app) => app.mountedSidebar === true || open.has(app.pluginId))
}

export function placesEnded(
  apps: readonly PlacedApp[],
  held: readonly HeldPlace[],
): readonly string[] {
  const listed = new Set(listedApps(apps, held).map((app) => app.pluginId))
  return held.flatMap(({ appId }) => (listed.has(appId) ? [] : [appId]))
}

export function projectsEnded(before: AppProjects, now: AppProjects): boolean {
  const listed = new Set(now.map(({ project }) => project))
  return before.some(({ project }) => !listed.has(project))
}

export function projectsUnread(
  before: AppProjects,
  now: AppProjects,
  projects: readonly { readonly id: string }[],
): boolean {
  const known = new Set([
    ...before.map(({ project }) => project),
    ...projects.map(({ id }) => id),
  ])
  return now.some(({ project }) => !known.has(project))
}

export function ownProjects<P extends { readonly id: string }>(
  projects: readonly P[],
  apps: AppProjects,
  sessions: Readonly<Record<string, { readonly channelId: string }>>,
): readonly P[] {
  if (apps.length === 0) return projects
  const used = new Set(Object.values(sessions).map(({ channelId }) => channelId))
  const hidden = new Set(
    apps
      .filter(({ keepsChats, project }) => keepsChats || !used.has(project))
      .map(({ project }) => project),
  )
  return projects.filter(({ id }) => !hidden.has(id))
}
