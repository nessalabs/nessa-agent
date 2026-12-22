import type { ArtifactKey } from "../../model/artifacts"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export function deleteOutput(key: ArtifactKey): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { outputs }) => {
    if (!outputs) throw new Error("Published files cannot be deleted here")
    const { sessionId } = key
    try {
      await outputs.delete(key)
    } finally {
      if (sessionId !== undefined)
        dispatch(workspaceActions.outputsRefreshed({ sessionId }))
    }
  }
}
