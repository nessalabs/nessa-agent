import { useCallback, useEffect } from "react"
import type { HostKind } from "../../../../host/features"
import { ProjectIconsProvider, projectIcons } from "../../../ui/app-face/project-icons"
import { readProjectIcon } from "../../adapters/store/channel-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useWorkspaceWindow } from "./use-workspace-window"
import { WorkspaceLayout, type SidebarRegion } from "./workspace-layout"

export type { SidebarRegion }

export function WorkspaceShell({
  region,
  hostKind,
  browserSurface,
}: {
  region: SidebarRegion
  hostKind: HostKind
  browserSurface: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const loadIcon = useCallback(
    (channelId: string) => dispatch(readProjectIcon({ channelId })),
    [dispatch],
  )
  const channels = useWorkspaceSelector((root) => root.workspace.channels)
  useEffect(() => {
    if (channels.length === 0) return
    const known = new Set(channels.map((channel) => channel.id))
    projectIcons.forget((project) => known.has(project))
  }, [channels])
  return (
    <ProjectIconsProvider value={loadIcon}>
      <WorkspaceLayout {...useWorkspaceWindow({ region, hostKind, browserSurface })} />
    </ProjectIconsProvider>
  )
}
