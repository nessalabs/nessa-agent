import { useLayoutEffect } from "react"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { issuesActions, shownTab } from "../adapters/store/issues-store"
import { pagesOf } from "../model/page-panes"
import type { WithIssues } from "./issues-selector"

export function usePagesInProjects(projectsShown: boolean): void {
  const dispatch = useWorkspaceDispatch()
  const stranded = useWorkspaceSelector(
    (root) =>
      !projectsShown &&
      (pagesOf(root.workspace.panes).length > 0 ||
        ["artifact", "view"].includes(
          shownTab((root as unknown as WithIssues).issues.places)?.tab?.kind ?? "",
        )),
  )
  useLayoutEffect(() => {
    if (stranded) dispatch(issuesActions.allShown())
  }, [dispatch, stranded])
}
