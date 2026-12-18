import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import type { IssuesState } from "../adapters/store/issues-store"

type MaybeIssues = { issues?: IssuesState }

export function useShownProject(): string | null {
  return useWorkspaceSelector((state) => {
    const shown = (state as unknown as MaybeIssues).issues?.places.shown
    return shown?.kind === "project" ? shown.project : null
  })
}
