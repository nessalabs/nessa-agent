import type { Initiator } from "../../application/ports"
import type { WorkspaceCommand } from "./commands"

export function setUsageLimitAutoContinue({
  enabled,
  initiator,
}: {
  enabled: boolean
  initiator: Initiator
}): WorkspaceCommand<Promise<void>> {
  return async (_dispatch, _getState, { workspace }) => {
    await workspace.setUsageLimitAutoContinue(enabled, initiator)
  }
}
