import { parseWorkspaceLayout } from "../model/workspace-layout"
import { storedPreference } from "./stored-preference"

const workspaceLayoutPreference = storedPreference({
  key: "nessa.desktop.workspace-layout",
  parse: parseWorkspaceLayout,
})

export const useWorkspaceLayoutPreference = workspaceLayoutPreference.usePreference
export const currentWorkspaceLayout = workspaceLayoutPreference.current
