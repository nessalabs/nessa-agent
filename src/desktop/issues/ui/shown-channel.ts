import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import type { IssuesState } from "../adapters/store/issues-store"
import { channelOfPlace } from "../adapters/store/project-tabs-commands"

type MaybeIssues = { issues?: IssuesState }

export function useShownChannel(): string | null {
  return useWorkspaceSelector((state) => {
    const shown = (state as unknown as MaybeIssues).issues?.places.shown
    return shown?.kind === "project"
      ? channelOfPlace(state.workspace, shown.project)
      : null
  })
}
