import { useContext, useEffect, useLayoutEffect, useMemo } from "react"
import { useStore } from "react-redux"
import type { AppTabs } from "../../installed-apps/ui/app-tabs-context"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  answerAppOpenings,
  isAppInFront,
  listApps,
  openAppTabOnceReady,
  type AppTabStore,
} from "../adapters/store/app-tabs-commands"
import { placesActions, selectHeldApps } from "../adapters/store/places-slice"
import { appProjectsOf, placesEnded } from "../model/app-places"
import { useIssuesSelector } from "./issues-selector"

function after(ms: number, run: () => void): () => void {
  const timer = setTimeout(run, ms)
  return () => clearTimeout(timer)
}

export function useAppPlaces(drawn: boolean): AppTabs {
  const dispatch = useWorkspaceDispatch()
  const store = useStore() as unknown as AppTabStore
  const { listing } = useContext(InstalledAppsContext)
  const held = useIssuesSelector(selectHeldApps)
  const ready = useWorkspaceSelector(({ workspace }) => workspace.status === "ready")
  useLayoutEffect(() => {
    if (listing.kind === "ready") dispatch(listApps(appProjectsOf(listing.apps)))
  }, [dispatch, listing, ready])
  useEffect(() => {
    if (listing.kind !== "ready") return
    for (const appId of placesEnded(listing.apps, held))
      dispatch(placesActions.appClosed({ appId }))
  }, [dispatch, listing, held])
  return useMemo(
    () => ({
      drawn,
      answered: (appId, opens) => void dispatch(answerAppOpenings(appId, opens)),
      inFront: (appId, inView) => dispatch(isAppInFront({ appId, inView })),
      open: (asked, settled) => openAppTabOnceReady(store, asked, after, settled),
      forget: (appId) => void dispatch(answerAppOpenings(appId, [])),
    }),
    [store, dispatch, drawn],
  )
}
