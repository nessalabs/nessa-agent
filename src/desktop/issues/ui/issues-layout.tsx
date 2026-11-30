/**
 * The Issues layout: the channels sidebar beside the chosen project's issues.
 * The shell is the workspace's own (titlebar, keyboard, switcher, panes);
 * this layout only says that the content region is the issues view, which
 * hands the panes back when the person opens a thread.
 */
import type { HostKind } from "../../../host/features"
import { sidebarLimits } from "../../workspace/model/window-fit"
import { WorkspaceShell, type SidebarRegion } from "../../workspace"
import { IssuesContent } from "./issues-view"

const region: SidebarRegion = {
  sidebar: { variant: "channels", defaultWidth: 240, limits: sidebarLimits },
  sessionList: false,
  // The window tells agents it is in columns: the protocol's arrangement has
  // no Issues value, and the panes it shows are the columns' panes.
  arrangement: "columns",
  content: IssuesContent,
  rightPanel: false,
}

export function IssuesLayout(props: { hostKind: HostKind; browserSurface: boolean }) {
  return <WorkspaceShell region={region} {...props} />
}
