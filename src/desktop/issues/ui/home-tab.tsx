import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { pageNames } from "../../workspace/model/sidebar-view"
import { leadOf } from "../adapters/store/project-tabs-root"
import { homeOf } from "../model/space"
import { ProjectFace } from "./tab-faces"

export function useHomeTab(space: string): { text: string; icon: ReactNode } {
  const name = useWorkspaceSelector(
    (root) => root.workspace.channels.find((each) => each.id === space)?.name ?? "",
  )
  const working = useWorkspaceSelector((root) => {
    const lead = leadOf(root.workspace, space)
    return lead !== undefined && Object.hasOwn(root.workspace.sessions, lead)
      ? root.workspace.sessions[lead]?.status === "running"
      : false
  })
  return homeOf(space) === "library"
    ? { text: pageNames.library, icon: <DesktopIcon name="library" /> }
    : { text: name, icon: <ProjectFace project={space} working={working} /> }
}
