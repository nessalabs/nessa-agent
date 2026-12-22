import { useCallback } from "react"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { openBeside, openSession } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectSession,
  selectSessionListing,
} from "../../workspace/adapters/store/selectors"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { hereId } from "../../workspace/ui/share-people"
import { openedByApp, type OpenRefusal } from "../model/reference"
import { useAppProject } from "./use-app-project"

export function useOpenReference(
  appId: string,
  place: AppViewPlace,
): (asked: unknown) => OpenRefusal | undefined {
  const sidebar = useSidebarView()
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  const projectId = useAppProject(appId)
  return useCallback(
    (asked) => {
      const opened = openedByApp(asked, {
        projectId: projectId === undefined ? undefined : hereId(projectId),
        unread: (id) => selectSessionListing(store.getState(), hereId(id)) === "unread",
        projectOf: (id) => selectSession(store.getState(), hereId(id))?.channelId,
      })
      if (opened.kind === "refused") return opened.code
      const sessionId = hereId(opened.reference.conversationId)
      if (place === "pane") dispatch(openBeside({ sessionId }))
      else {
        dispatch(openSession({ sessionId }))
        sidebar?.dispatch({ type: "workspaceMoved" })
      }
      return undefined
    },
    [projectId, place, sidebar, store, dispatch],
  )
}
