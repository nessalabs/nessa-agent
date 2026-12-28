import { parseWorkspaceLayout } from "../model/workspace-layout"
import { storedPreference } from "./stored-preference"

const workspaceLayoutPreference = storedPreference({
  key: "nessa.desktop.workspace-layout",
  event: "nessa:workspace-layout",
  parse: parseWorkspaceLayout,
})

export const useWorkspaceLayoutPreference = workspaceLayoutPreference.usePreference
