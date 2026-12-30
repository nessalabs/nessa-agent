import type { ProjectBranches } from "../../model/chat-base"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export const chooseBase = workspaceActions.baseChosen

export function readBranches(
  channelId: string,
): WorkspaceCommand<Promise<ProjectBranches | null>> {
  return async (_dispatch, _getState, { channels }) => {
    if (!channels?.branches) return null
    return channels.branches(channelId)
  }
}
