import type { HostKind } from "../../../../host/features"
import { treeSidebarLimits } from "../../model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "./workspace-shell"

const region: SidebarRegion = {
  sidebar: { variant: "tree", defaultWidth: 256, limits: treeSidebarLimits },
  sessionList: false,
  arrangement: "sidebar",
}

export function SessionsInSidebar(props: {
  hostKind: HostKind
  browserSurface: boolean
}) {
  return <WorkspaceShell region={region} {...props} />
}
