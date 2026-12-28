import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { terminalOpenFailureNote } from "../../workspace/model/terminal"
import type { ShownPlace } from "../../workspace/model/app-view"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import {
  frameBridge,
  type FrameBridge,
  type FramePicks,
  type FrameTabs,
} from "../adapters/frame-bridge-driver"
import { appName } from "../model/app-name"
import { refusalWords, type AskedFrom } from "../model/app-tabs"
import { AppTabsContext } from "./app-tabs-context"
import { InstalledAppsContext } from "./installed-apps-context"

export function useFrameBridge(
  appId: string,
  view: string,
  place: ShownPlace,
  {
    at,
    tab,
    sessionId,
    onOpened,
    picks,
  }: {
    readonly at?: string
    readonly tab?: string
    readonly sessionId?: string
    readonly onOpened?: () => void
    readonly picks?: FramePicks
  } = {},
): FrameBridge | undefined {
  const { appSessions, listing, pickedCommands } = useContext(InstalledAppsContext)
  const appTabs = useContext(AppTabsContext)
  const sidebar = useSidebarView()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const [bridge, setBridge] = useState<FrameBridge>()
  const projectId =
    listing.kind === "ready"
      ? listing.apps.find((app) => app.pluginId === appId)?.setup?.projectId
      : undefined
  const tabs = useRef<FrameTabs | undefined>(undefined)
  const failure = `app-tab:${appId}`
  const refused = (code: string) => {
    const { title, detail } = refusalWords(appName(appId), code)
    raise({ key: failure, title, body: detail })
  }
  const covered = sidebar !== null && sidebar.state.view !== "tasks"
  const inView = useRef<AskedFrom | null>(null)
  inView.current = covered
    ? null
    : place === "tab"
      ? { kind: "tab", at: at ?? null }
      : place === "pane"
        ? { kind: "pane" }
        : place === "focus"
          ? { kind: "focus", view }
          : tab !== undefined
            ? { kind: "newTab", tab }
            : { kind: "home" }
  const waits = useRef(new Set<{ stop: () => void }>())
  const stopWaiting = () => {
    for (const wait of waits.current) wait.stop()
    waits.current.clear()
  }
  tabs.current = {
    refused,
    inFront: () => appTabs.inFront(appId, inView.current),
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
        (outcome) => {
          waits.current.delete(wait)
          if (outcome.kind === "opened") {
            resolve(failure)
            onOpened?.()
          } else if (outcome.kind === "terminalFailed") {
            const { key, title, body } = terminalOpenFailureNote(outcome.error, {
              key: failure,
            })
            raise({ key, title, body })
          } else refused("app_tab_not_loaded")
        },
      )
    },
  }
  const declared = useRef<readonly string[]>([])
  useLayoutEffect(() => {
    const app =
      listing.kind === "ready"
        ? listing.apps.find((each) => each.pluginId === appId)
        : undefined
    declared.current = (app?.commands ?? [])
      .filter((command) => command.view === view)
      .map((command) => command.id)
  }, [listing, appId, view])
  useEffect(() => {
    const page = { appId, view }
    const inPane = place === "pane"
    const made = frameBridge(
      appId,
      {
        view,
        place,
        ...(sessionId === undefined ? {} : { sessionId }),
      },
      appSessions,
      crypto.randomUUID(),
      {
        open: (tab, opens) => tabs.current?.open(tab, opens),
        refused: (code) => tabs.current?.refused(code),
        inFront: () => tabs.current?.inFront() ?? false,
        ended: () => tabs.current?.ended(),
        dropped: () => tabs.current?.dropped(),
      },
      () => {
        const picked = inPane ? pickedCommands.take(page) : undefined
        if (picked && declared.current.includes(picked.id)) return picked
        if (picked) pickedCommands.settled(page)
        return undefined
      },
      undefined,
      () => document.hasFocus(),
      picks,
    )
    const attended = () => made.attended()
    window.addEventListener("focus", attended)
    const unwatch = inPane
      ? pickedCommands.watch(page, () => made.commandWaiting())
      : undefined
    setBridge(made)
    return () => {
      stopWaiting()
      window.removeEventListener("focus", attended)
      unwatch?.()
      made.end()
    }
  }, [appId, view, place, sessionId, appSessions, pickedCommands, picks])
  useEffect(() => {
    bridge?.at(at)
  }, [bridge, at])
  useEffect(() => {
    bridge?.project(projectId)
  }, [bridge, projectId])
  useEffect(() => {
    bridge?.tabsDrawn(appTabs.drawn)
  }, [bridge, appTabs.drawn])
  return bridge
}
