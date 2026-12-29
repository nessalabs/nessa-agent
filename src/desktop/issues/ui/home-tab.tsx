import type { ReactNode } from "react"
import { appName } from "../../installed-apps/model/app-name"
import { GlyphTile } from "../../ui/app-face/app-face"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { pageNames } from "../../workspace/model/sidebar-view"
import { leadOf } from "../adapters/store/project-tabs-root"
import { spaceOf } from "../model/space"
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
  const place = spaceOf(space)
  if (place.kind === "library")
    return {
      text: pageNames.library,
      icon: (
        <GlyphTile>
          <DesktopIcon name="library" />
        </GlyphTile>
      ),
    }
  return {
    text: place.kind === "app" ? appName(place.appId ?? "") : name,
    icon: <ProjectFace project={space} working={working} />,
  }
}
