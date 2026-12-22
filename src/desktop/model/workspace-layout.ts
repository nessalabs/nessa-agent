import { pagesMockOn } from "../pages-mock/flag"
import { projectMockOn } from "./project-mock"

/**
 * How the window lays out its workspace, chosen in Settings › Workspace ›
 * Layout: three columns (sidebar, a channel's session list, chat), sessions
 * listed under their channels in the sidebar, or a project's issues beside the
 * sidebar (`src/desktop/issues/`).
 */
export const workspaceLayouts = [
  { id: "columns", label: "Three columns" },
  { id: "sidebar", label: "Sessions in sidebar" },
  { id: "issues", label: "Issues" },
] as const

export type WorkspaceLayoutId = (typeof workspaceLayouts)[number]["id"]

export const defaultWorkspaceLayout: WorkspaceLayoutId = projectMockOn || pagesMockOn
  ? "issues"
  : "columns"

/** Reads a stored or requested layout, falling back to the default for anything unknown. */
export function parseWorkspaceLayout(value: unknown): WorkspaceLayoutId {
  return (
    workspaceLayouts.find((layout) => layout.id === value)?.id ?? defaultWorkspaceLayout
  )
}
