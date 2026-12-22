import { useContext, useMemo } from "react"
import type { ViewOpens } from "../../model/view-opens"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { paneShowingItem } from "../../workspace/application/workspace-state"
import { appItem, type AppViewRef } from "../../workspace/model/pane-item"
import { openBeside, openSession } from "../../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectContentKind,
  selectPanes,
  selectSession,
  selectSessionListing,
} from "../../workspace/adapters/store/selectors"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { hereId } from "../../workspace/ui/share-people"
import { shownFor, type ShowRefusal } from "../model/reference"
import { InstalledAppsContext } from "./installed-apps-context"

export interface OpenReference {
  readonly open: (reference: unknown, opens?: ViewOpens) => ShowRefusal | undefined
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
          selectContentKind(state) === "panes"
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
        pickedCommands.settled(page)
        const panes = selectPanes(store.getState())
        const own =
          place === "pane" && panes
            ? paneShowingItem(panes, appItem(page))?.key
            : undefined
        dispatch(
          opens === "beside"
            ? openBeside({ sessionId, target: own })
            : openSession({ sessionId, pane: own }),
        )
        if (place === "sidebar") sidebar?.dispatch({ type: "workspaceMoved" })
        return undefined
      },
    }
  }, [appId, view, place, pickedCommands, sidebar, store, dispatch])
}
