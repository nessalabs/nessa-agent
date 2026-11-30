import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import { IssuesContent } from "./issues-view"

const region: SidebarRegion = {
  sidebar: { variant: "channels", defaultWidth: 240, limits: sidebarLimits },
  sessionList: false,
  arrangement: "columns",
  content: IssuesContent,
  rightPanel: false,
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return <WorkspaceShell region={region} {...props} />
}
