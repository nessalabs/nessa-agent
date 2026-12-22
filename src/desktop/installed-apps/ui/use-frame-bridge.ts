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
  const covered = sidebar !== null && sidebar.state.view !== "tasks"
  const inView = useRef<"home" | "pane" | null>(null)
  inView.current = covered ? null : place === "pane" ? "pane" : "home"
  const waits = useRef(new Set<{ stop: () => void }>())
  const stopWaiting = () => {
    for (const wait of waits.current) wait.stop()
    waits.current.clear()
  }
  tabs.current = {
    refused,
    dropped: stopWaiting,
    ended: () => {
      stopWaiting()
      appTabs.forget(appId)
    },
    open: (tab, opens) => {
      appTabs.answered(appId, opens)
      const wait = { stop: () => {} }
      waits.current.add(wait)
      wait.stop = appTabs.open(
        () => ({ appId, tab, inView: inView.current }),
        (opened) => {
          waits.current.delete(wait)
          if (opened) resolve(failure)
          else refused("app_tab_not_loaded")
        },
      )
    },
  }
  useEffect(() => {
    const made = frameBridge(appId, { view, place }, appSessions, crypto.randomUUID(), {
      open: (tab, opens) => tabs.current?.open(tab, opens),
      refused: (code) => tabs.current?.refused(code),
      ended: () => tabs.current?.ended(),
      dropped: () => tabs.current?.dropped(),
    })
    setBridge(made)
    return () => {
      stopWaiting()
      made.end()
    }
  }, [appId, view, place, appSessions])
  useEffect(() => {
    bridge?.project(projectId)
  }, [bridge, projectId])
  useEffect(() => {
    bridge?.tabsDrawn(appTabs.drawn)
  }, [bridge, appTabs.drawn])
  return bridge
}
