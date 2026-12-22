import { useContext, useMemo } from "react"
import type { AppViewPlace, Opens } from "../../workspace/model/app-view"
import { appItem, paneItemKey, type AppViewRef } from "../../workspace/model/pane-item"
import { openBeside, openSession } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectContentKind,
  selectInFront,
  selectSession,
  selectSessionListing,
} from "../../workspace/adapters/store/selectors"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { hereId } from "../../workspace/ui/share-people"
import { shownFor, type ShowRefusal } from "../model/reference"
import { InstalledAppsContext } from "./installed-apps-context"

export interface OpenReference {
  readonly open: (reference: unknown, opens?: Opens) => ShowRefusal | undefined
  readonly mayOpen: () => boolean
}

export function useOpenReference(
  { appId, view }: AppViewRef,
  place: AppViewPlace,
): OpenReference {
  const { pickedCommands } = useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  const store = useWorkspaceStore()
  const dispatch = useWorkspaceDispatch()
  return useMemo(() => {
    const page = { appId, view }
    return {
      mayOpen: () => {
        const state = store.getState()
        return (
          place === "pane" &&
          pickedCommands.mayOpen(page) &&
          selectContentKind(state) === "panes" &&
          selectInFront(state) === paneItemKey(appItem(page))
        )
      },
      open: (reference, opens = place === "pane" ? "beside" : "here") => {
        const shown = shownFor(reference, (id) => {
          const state = store.getState()
          if (selectSessionListing(state, hereId(id)) === "unread") return "unread"
          return selectSession(state, hereId(id)) === undefined ? "unlisted" : "listed"
        })
        if (shown.kind === "refused") return shown.code
        const sessionId = hereId(shown.conversationId)
        pickedCommands.opened(page)
        dispatch(
          opens === "beside" ? openBeside({ sessionId }) : openSession({ sessionId }),
        )
        if (place === "sidebar") sidebar?.dispatch({ type: "workspaceMoved" })
        return undefined
      },
    }
  }, [appId, view, place, pickedCommands, sidebar, store, dispatch])
}
