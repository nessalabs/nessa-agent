import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import type { IssuesState } from "../adapters/store/issues-store"

export type WithIssues = { issues: IssuesState }

export function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}
