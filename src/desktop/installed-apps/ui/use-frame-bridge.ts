import { useContext, useEffect, useRef, useState } from "react"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import type { AppViewPlace } from "../../workspace/model/app-view"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import {
  frameBridge,
  type FrameBridge,
  type FrameTabs,
} from "../adapters/frame-bridge-driver"
import { appName } from "../model/app-name"
import { refusalWords } from "../model/app-tabs"
import { AppTabsContext } from "./app-tabs-context"
import { InstalledAppsContext } from "./installed-apps-context"

export function useFrameBridge(
  appId: string,
  view: string,
  place: AppViewPlace,
): FrameBridge | undefined {
  const { appSessions, listing } = useContext(InstalledAppsContext)
  const appTabs = useContext(AppTabsContext)
  const sidebar = useSidebarView()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const [bridge, setBridge] = useState<FrameBridge>()
  const projectId =
    listing.kind === "ready"
      ? listing.apps.find((app) => app.appId === appId)?.setup?.projectId
      : undefined
  const tabs = useRef<FrameTabs | undefined>(undefined)
  const failure = `app-tab:${appId}`
  const refused = (code: string) => {
    const { title, detail } = refusalWords(appName(appId), code)
    raise({ key: failure, title, body: detail })
  }
  tabs.current = {
    refused,
    ended: () => appTabs.forget(appId),
    open: (tab, opens) => {
      const beside = place === "pane" ? "pane" : "home"
      const covered = sidebar !== null && sidebar.state.view !== "tasks"
      const inView = covered ? null : beside
      if (appTabs.open({ appId, tab, opens, inView })) resolve(failure)
      else refused("app_tab_not_loaded")
    },
  }
  useEffect(() => {
    const made = frameBridge(appId, { view, place }, appSessions, crypto.randomUUID(), {
      open: (tab, opens) => tabs.current?.open(tab, opens),
      refused: (code) => tabs.current?.refused(code),
      ended: () => tabs.current?.ended(),
    })
    setBridge(made)
    return () => made.end()
  }, [appId, view, place, appSessions])
  useEffect(() => {
    bridge?.project(projectId)
  }, [bridge, projectId])
  useEffect(() => {
    bridge?.tabsDrawn(appTabs.drawn)
  }, [bridge, appTabs.drawn])
  return bridge
}
