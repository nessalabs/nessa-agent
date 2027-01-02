import { entry } from "../../application/workspace-state"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const { projectBranchesAnswered, projectBranchesAsked, projectBranchesMissed } =
  workspaceActions

export const chooseBase = workspaceActions.baseChosen

export function readBranches(projectId: string): WorkspaceCommand<Promise<boolean>> {
  return async (dispatch, getState, { channels }) => {
    dispatch(projectBranchesAsked({ projectId }))
    const ask = entry(getState().workspace.branchReads, projectId)?.asked ?? 0
    try {
      const branches = (await channels?.branches?.(projectId)) ?? null
      dispatch(projectBranchesAnswered({ projectId, ask, branches }))
      return true
    } catch (error) {
      console.warn("Could not read a project's branches", error)
      dispatch(projectBranchesMissed({ projectId, ask }))
      return false
    }
  }
}
