import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import { issuesActions } from "../adapters/store/issues-store"
import { IssuesContent } from "./issues-view"
import { IssuesSidebar } from "./issues-sidebar"

const region: SidebarRegion = {
  sidebar: {
    variant: "channels",
    defaultWidth: 232,
    limits: sidebarLimits,
    view: IssuesSidebar,
  },
  sessionList: false,
  arrangement: "columns",
  content: IssuesContent,
  rightPanel: false,
  showAgents: () => issuesActions.allShown(),
  titlebarNewSession: false,
  newItem: () => issuesActions.newTaskAsked(),
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return <WorkspaceShell region={region} {...props} />
}
