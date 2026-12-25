import { useCallback } from "react"
import { useDispatch, useStore } from "react-redux"
import { isDefaultChannel } from "../../workspace/model/gateway-id"
import type { IssueLink } from "../../workspace"
import {
  issuesActions,
  selectIssuesOfThread,
  type ThreadIssue,
} from "../adapters/store/issues-store"
import type { ThreadProjectOf } from "../adapters/store/thread-issues"
import { useProjectOf } from "./every-project"

type WithIssues = Parameters<typeof selectIssuesOfThread>[0]

const open = (issue: ThreadIssue) =>
  issue.status !== "done" && issue.status !== "canceled"

export function issueOfThread(
  state: WithIssues,
  sessionId: string,
  projectOf?: ThreadProjectOf,
): ThreadIssue | undefined {
  const issues = selectIssuesOfThread(state, sessionId, projectOf)
  return (
    issues.find((each) => each.role === "lead" && open(each)) ??
    issues.find(open) ??
    issues[0]
  )
}

export function taskShown(task: { project: string; issueId: string }) {
  return isDefaultChannel(task.project)
    ? issuesActions.allPageShown(task)
    : issuesActions.taskOpened(task)
}

export function useNeedsYouLink(): IssueLink {
  const store = useStore<WithIssues>()
  const dispatch = useDispatch()
  const projectOf = useProjectOf()
  return useCallback(
    (sessionId: string) => {
      const issue = issueOfThread(store.getState(), sessionId, projectOf)
      return issue
        ? {
            label: `Open task #${issue.number}`,
            open: () =>
              dispatch(taskShown({ project: issue.project, issueId: issue.issueId })),
          }
        : null
    },
    [store, dispatch, projectOf],
  )
}
