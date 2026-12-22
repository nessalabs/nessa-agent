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
import { shownFor, type ShowRefusal } from "../model/reference"

export function useOpenReference(
  place: AppViewPlace,
): (reference: unknown) => ShowRefusal | undefined {
  const sidebar = useSidebarView()
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  return useCallback(
    (reference) => {
      const shown = shownFor(reference, (id) => {
        const state = store.getState()
        if (selectSessionListing(state, hereId(id)) === "unread") return "unread"
        return selectSession(state, hereId(id)) === undefined ? "unlisted" : "listed"
      })
      if (shown.kind === "refused") return shown.code
      const sessionId = hereId(shown.conversationId)
      if (place === "pane") dispatch(openBeside({ sessionId }))
      else {
        dispatch(openSession({ sessionId }))
        sidebar?.dispatch({ type: "workspaceMoved" })
      }
      return undefined
    },
    [place, sidebar, store, dispatch],
  )
}
