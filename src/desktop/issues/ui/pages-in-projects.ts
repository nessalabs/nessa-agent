import { useLayoutEffect } from "react"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { issuesActions } from "../adapters/store/issues-store"
import { pagesOf } from "../model/page-panes"

export function usePagesInProjects(projectsShown: boolean): void {
  const dispatch = useWorkspaceDispatch()
  const stranded = useWorkspaceSelector(
    ({ workspace }) => !projectsShown && pagesOf(workspace.panes).length > 0,
  )
  useLayoutEffect(() => {
    if (stranded) dispatch(issuesActions.allShown())
  }, [dispatch, stranded])
}
