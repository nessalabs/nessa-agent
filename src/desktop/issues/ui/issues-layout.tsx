import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import { issuesActions } from "../adapters/store/issues-store"
import { IssuesContent } from "./issues-view"

const region: SidebarRegion = {
  sidebar: { variant: "channels", defaultWidth: 240, limits: sidebarLimits },
  sessionList: false,
  arrangement: "columns",
  content: IssuesContent,
  rightPanel: false,
  showAgents: () => issuesActions.shown({ kind: "agents", filter: "all" }),
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return <WorkspaceShell region={region} {...props} />
}
