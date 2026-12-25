import { useContext, useLayoutEffect, useRef } from "react"
import { appName } from "../../installed-apps/model/app-name"
import { sidebarView } from "../../installed-apps/model/app-views"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { useAppContent } from "../../workspace/ui/app-content"
import { useKeptApps } from "../../workspace/ui/chrome/kept-apps"
import { selectHeldApps, shownTab } from "../adapters/store/places-slice"
import { listedApps } from "../model/app-places"
import { spaceOf } from "../model/space"
import { useIssuesSelector } from "./issues-selector"
import { useStripShown } from "./strip-shown"
import "./app-homes.css"

export function AppHomes() {
  const content = useAppContent()
  const { listing } = useContext(InstalledAppsContext)
  const held = useIssuesSelector(selectHeldApps)
  const place = useIssuesSelector(({ issues }) => {
    const shown = shownTab(issues.places)
    return shown !== null && shown.tab === null ? shown.project : null
  })
  const space = place === null ? null : spaceOf(place)
  const active = space?.kind === "app" ? space.appId : null
  const strip = useStripShown(active === null ? null : place)
  const apps = listing.kind === "ready" ? listing.apps : undefined
  const kept = useKeptApps(
    active ?? undefined,
    apps && listedApps(apps, held).map((app) => app.pluginId),
  )
  const homes = useRef(new Map<string, HTMLElement>())
  useLayoutEffect(() => {
    const focused = document.activeElement
    const left = [...homes.current].some(
      ([appId, home]) => appId !== active && home.contains(focused),
    )
    if (left)
      document
        .querySelector<HTMLElement>('.project-tabs [role="tab"][aria-selected="true"]')
        ?.focus()
  }, [active])
  return kept.map((appId) => {
    const app = apps?.find((each) => each.pluginId === appId)
    const shown = appId === active
    return (
      <section
        key={appId}
        ref={(home) => {
          if (home) homes.current.set(appId, home)
          return () => {
            homes.current.delete(appId)
          }
        }}
        className="app-home nessa-inset-panel"
        data-flip="region"
        data-flip-id={`app-home:${appId}`}
        data-app-home={appId}
        data-strip={strip || undefined}
        aria-label={appName(appId)}
        hidden={!shown}
        inert={!shown}
      >
        {content?.({
          appId,
          view: app && (sidebarView(app) ?? app.views[0])?.id,
          place: "sidebar",
        })}
      </section>
    )
  })
}
