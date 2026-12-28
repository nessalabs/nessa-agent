import type { AppViewEntry, AppViewPlace } from "../../workspace/model/app-view"
import { appName } from "./app-name"

export interface DeclaredView {
  readonly id: string
  readonly title?: string
  readonly places: readonly AppViewPlace[]
  readonly opens: AppViewEntry["opens"]
}

export const wholeAppView = {
  id: "main",
  places: ["pane"] as "pane"[],
  opens: "here",
} satisfies DeclaredView

interface HasViews {
  readonly pluginId: string
  readonly views: readonly DeclaredView[]
}

export function asksForSidebar(views: readonly DeclaredView[]): boolean {
  return views.some((view) => view.places.includes("sidebar"))
}

export function sidebarView(app: HasViews): DeclaredView | undefined {
  return (
    app.views.find((view) => view.places.includes("sidebar")) ??
    app.views.find((view) => view.places.some((place) => place !== "focus"))
  )
}

export function mayHaveSidebarRow(app: HasViews): boolean {
  return app.views.length === 0 || sidebarView(app) !== undefined
}

export function newTabView(
  apps: readonly HasViews[] | undefined,
  appId: string | null,
): DeclaredView | undefined {
  return apps
    ?.find((app) => app.pluginId === appId)
    ?.views.find((view) => view.places.includes("newTab"))
}

export function viewTitle(
  views: readonly AppViewEntry[],
  shown: { readonly appId: string; readonly view: string },
): string {
  const entry = views.find(
    (each) => each.appId === shown.appId && each.view === shown.view,
  )
  return entry?.title ?? appName(shown.appId)
}

export function paneViews(apps: readonly HasViews[]): readonly AppViewEntry[] {
  return apps.flatMap((app) =>
    app.views
      .filter((view) => view.places.includes("pane"))
      .map((view) => ({
        appId: app.pluginId,
        view: view.id,
        title: view.title ?? appName(app.pluginId),
        appName: appName(app.pluginId),
        opens: view.opens,
      })),
  )
}
