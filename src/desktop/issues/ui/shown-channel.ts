import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import type { IssuesState } from "../adapters/store/issues-store"
import { channelOfPlace } from "../adapters/store/project-tabs-root"

type MaybeIssues = { issues?: IssuesState }

export function useShownChannel(): string | null {
  return useWorkspaceSelector((state) => {
    const { issues } = state as unknown as MaybeIssues
    const shown = issues?.places.shown
    return issues !== undefined && shown?.kind === "project"
      ? channelOfPlace({ workspace: state.workspace, issues }, shown.project)
      : null
  })
}
