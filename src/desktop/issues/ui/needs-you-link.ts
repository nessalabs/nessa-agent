import { useCallback } from "react"
import { useDispatch, useStore } from "react-redux"
import type { IssueLink } from "../../workspace"
import {
  issuesActions,
  selectIssuesOfThread,
  type ThreadIssue,
} from "../adapters/store/issues-store"

type WithIssues = Parameters<typeof selectIssuesOfThread>[0]

const open = (issue: ThreadIssue) =>
  issue.status !== "done" && issue.status !== "canceled"

export function issueOfThread(
  state: WithIssues,
  sessionId: string,
): ThreadIssue | undefined {
  const issues = selectIssuesOfThread(state, sessionId)
  return (
    issues.find((each) => each.role === "lead" && open(each)) ??
    issues.find(open) ??
    issues[0]
  )
}

export function useNeedsYouLink(): IssueLink {
  const store = useStore<WithIssues>()
  const dispatch = useDispatch()
  return useCallback(
    (sessionId: string) => {
      const issue = issueOfThread(store.getState(), sessionId)
      return issue
        ? {
            label: `Open issue #${issue.number}`,
            open: () =>
              dispatch(
                issuesActions.shown({
                  kind: "page",
                  project: issue.project,
                  issueId: issue.issueId,
                }),
              ),
          }
        : null
    },
    [store, dispatch],
  )
}
