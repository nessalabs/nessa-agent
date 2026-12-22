import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import {
  issuesActions,
  selectIssuesShown,
  type IssuesState,
} from "../adapters/store/issues-store"
import { projectLanding } from "../adapters/store/link-landing"
import { IssuesContent } from "./issues-view"
import { IssuesSidebar } from "./issues-sidebar"
import { TitlebarNewTab } from "./general-tabs"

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
  titlebarExtra: TitlebarNewTab,
  newItem: () => issuesActions.newTaskAsked(),
  links: projectLanding,
  activeChannel: (state) => {
    const shown = selectIssuesShown(state as { issues: IssuesState })
    if (shown.kind === "project" || shown.kind === "page") return shown.project
    return undefined
  },
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return <WorkspaceShell region={region} {...props} />
}
