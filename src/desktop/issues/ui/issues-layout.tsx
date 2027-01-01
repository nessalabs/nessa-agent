import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import type { WorkspaceState } from "../../workspace/application/workspace-state"
import { issuesActions, type IssuesState } from "../adapters/store/issues-store"
import { shownChannel } from "../adapters/store/project-tabs-root"
import { newTask, showApp, showLibrary } from "../adapters/store/project-tabs-commands"
import { projectLanding } from "../adapters/store/link-landing"
import { issuesPlace } from "../adapters/store/window-places"
import { IssuesContent } from "./issues-view"
import { KeptPagesProvider } from "./kept-pages"
import { IssuesSidebar } from "./issues-sidebar"
import { SetAsideHost } from "./set-aside"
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
  showLibrary,
  showApp,
  titlebarNewSession: false,
  titlebarExtra: TitlebarNewTab,
  newItem: newTask,
  links: projectLanding,
  placeInFront: issuesPlace,
  activeChannel: (state) =>
    shownChannel(state as { issues: IssuesState; workspace: WorkspaceState }),
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return (
    <KeptPagesProvider>
      <SetAsideHost />
      <WorkspaceShell region={region} {...props} />
    </KeptPagesProvider>
  )
}
