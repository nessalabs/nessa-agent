import type { FilePart } from "../../model/transcript"
import { sessionOf } from "../../application/workspace-state"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export function unpublishOutput({
  sessionId,
  file,
}: {
  sessionId: string
  file: Pick<FilePart, "digest" | "mimeType" | "size">
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { outputs }) => {
    if (!outputs) throw new Error("Published files cannot be deleted here")
    if (!sessionOf(getState().workspace, sessionId)) throw new Error("No such session")
    try {
      await outputs.unpublish(sessionId, file)
    } finally {
      dispatch(workspaceActions.outputsRefreshed({ sessionId }))
    }
  }
}
