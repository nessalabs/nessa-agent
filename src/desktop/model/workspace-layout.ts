import { projectMockOn } from "./project-mock"

export const workspaceLayouts = [
  { id: "columns", label: "Three columns" },
  { id: "sidebar", label: "Chats in sidebar" },
  { id: "issues", label: "Issues" },
] as const

export type WorkspaceLayoutId = (typeof workspaceLayouts)[number]["id"]

export const defaultWorkspaceLayout: WorkspaceLayoutId = projectMockOn
  ? "issues"
  : "columns"

export function parseWorkspaceLayout(value: unknown): WorkspaceLayoutId {
  return (
    workspaceLayouts.find((layout) => layout.id === value)?.id ?? defaultWorkspaceLayout
  )
}
