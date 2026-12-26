import { useContext, useLayoutEffect, useRef } from "react"
import { appName } from "../../installed-apps/model/app-name"
import { newTabView, sidebarView } from "../../installed-apps/model/app-views"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { useAppContent } from "../../workspace/ui/app-content"
import { useKeptApps } from "../../workspace/ui/chrome/kept-apps"
import { selectAppTabs, selectHeldApps, shownTab } from "../adapters/store/places-slice"
import { listedApps } from "../model/app-places"
import { appSpaceOf, spaceOf } from "../model/space"
import { useIssuesSelector } from "./issues-selector"
import { useStripShown } from "./strip-shown"
import "./app-homes.css"

export function AppHomes() {
  const content = useAppContent()
  const { listing } = useContext(InstalledAppsContext)
  const held = useIssuesSelector(selectHeldApps)
  const apps = listing.kind === "ready" ? listing.apps : undefined
  const tabs = useIssuesSelector(selectAppTabs)
  const views = tabs.filter(
    ({ appId, tab }) => tab.kind === "view" || newTabView(apps, appId) !== undefined,
  )
  const place = useIssuesSelector(({ issues }) => {
    const shown = shownTab(issues.places)
    return shown !== null &&
      (shown.tab === null
        ? spaceOf(shown.project).kind === "app"
        : shown.tab.kind === "view" ||
          (shown.tab.kind === "new" && spaceOf(shown.project).kind === "app"))
      ? shown.project
      : null
  })
  const active = useIssuesSelector(({ issues }) => {
    const shown = place === null ? null : shownTab(issues.places)
    return shown === null ? null : (shown.tab?.id ?? shown.project)
  })
  const strip = useStripShown(active === null ? null : place)
  const kept = useKeptApps(
    active ?? undefined,
    apps && [
      ...listedApps(apps, held).map((app) => appSpaceOf(app.pluginId)),
      ...views.map(({ tab }) => tab.id),
    ],
  )
  const homes = useRef(new Map<string, HTMLElement>())
  const opensNewTab = views.some(({ tab }) => tab.kind === "new" && tab.id === active)
  const before = useRef(active)
  useLayoutEffect(() => {
    if (before.current === active) return
    before.current = active
    const focused = document.activeElement
    const left = [...homes.current].some(
      ([id, home]) => id !== active && home.contains(focused),
    )
    if (left || opensNewTab || focused === document.body)
      document
        .querySelector<HTMLElement>('.project-tabs [role="tab"][aria-selected="true"]')
        ?.focus()
  }, [active, opensNewTab])
  return kept.map((id) => {
    const view = views.find((each) => each.tab.id === id)
    const at = view?.tab.kind === "view" ? view.tab.at : null
    const own = view?.tab.kind === "new" ? newTabView(apps, view.appId) : undefined
    const space = spaceOf(id)
    const appId = view?.appId ?? (space.kind === "app" ? space.appId : null)
    if (appId === null) return null
    const app = apps?.find((each) => each.pluginId === appId)
    const shown = id === active
    return (
      <section
        key={id}
        ref={(home) => {
          if (home) homes.current.set(id, home)
          return () => {
            homes.current.delete(id)
          }
        }}
        className="app-home nessa-inset-panel"
        data-app-home={view ? undefined : appId}
        data-app-view={view?.tab.id}
        data-strip={strip || undefined}
        aria-label={view?.tab.kind === "view" ? view.tab.title : appName(appId)}
        hidden={!shown}
        inert={!shown}
      >
        {content?.({
          appId,
          view: own?.id ?? (app && (sidebarView(app) ?? app.views[0])?.id),
          place: own ? "newTab" : view ? "tab" : "sidebar",
          ...(at === null ? {} : { at }),
          ...(own ? { tab: id } : {}),
        })}
      </section>
    )
  })
}
