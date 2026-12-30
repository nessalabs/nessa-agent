import type { LibraryOpening } from "../../library/open-library"
import type { PlaceStanding, TrailPlace } from "./window-trail"

export const sidebarPlaces = [
  { id: "devices", name: "Devices" },
  { id: "github", name: "Issues" },
] as const

export type SidebarPlaceId = (typeof sidebarPlaces)[number]["id"]

export const pageNames = {
  shared: "Shared with you",
  library: "Library",
  handoffs: "Handoffs",
} as const

export interface SharedOpen {
  readonly kind: "issue" | "project"
  readonly id: string
  readonly gatewayId?: string
}

export interface SidebarViewState {
  readonly view: "tasks" | "places" | "shared" | "library" | "handoffs" | "app"
  readonly place: SidebarPlaceId
  readonly shared: SharedOpen | null
  readonly appId: string | null
  readonly library?: LibraryOpening
}

export type SidebarViewEvent =
  | { readonly type: "flip" }
  | { readonly type: "pick"; readonly place: SidebarPlaceId }
  | { readonly type: "workspaceMoved" }
  | { readonly type: "showShared"; readonly open: SharedOpen | null }
  | { readonly type: "showLibrary"; readonly at?: LibraryOpening }
  | { readonly type: "showHandoffs" }
  | { readonly type: "showApp"; readonly appId: string }
  | { readonly type: "closeApp" }
  | { readonly type: "appRemoved"; readonly appId: string }

export function onPageView(state: SidebarViewState): boolean {
  return state.view !== "tasks"
}

export const initialSidebarView: SidebarViewState = {
  view: "tasks",
  place: sidebarPlaces[0].id,
  shared: null,
  appId: null,
}

export function nextSidebarView(
  state: SidebarViewState,
  event: SidebarViewEvent,
): SidebarViewState {
  const next = stepSidebarView(state, event)
  return next.view === "library" ? next : withoutOpening(next)
}

function withoutOpening(state: SidebarViewState): SidebarViewState {
  if (state.library === undefined) return state
  const { library: _, ...left } = state
  return left
}

function stepSidebarView(
  state: SidebarViewState,
  event: SidebarViewEvent,
): SidebarViewState {
  switch (event.type) {
    case "flip":
      return {
        ...state,
        view: state.view === "places" ? "tasks" : "places",
        shared: null,
        appId: null,
      }
    case "pick":
      return state.view === "places" && state.place === event.place
        ? state
        : { view: "places", place: event.place, shared: null, appId: null }
    case "workspaceMoved":
      return state.view === "tasks"
        ? state
        : { ...state, view: "tasks", shared: null, appId: null }
    case "showShared":
      return state.view === "shared" && sameOpen(state.shared, event.open)
        ? state
        : { ...state, view: "shared", shared: event.open, appId: null }
    case "showLibrary":
      return state.view === "library" &&
        event.at === undefined &&
        state.library?.page === undefined
        ? state
        : {
            ...withoutOpening(state),
            view: "library",
            shared: null,
            appId: null,
            ...(event.at ? { library: event.at } : {}),
          }
    case "showHandoffs":
      return state.view === "handoffs"
        ? state
        : { ...state, view: "handoffs", shared: null, appId: null }
    case "showApp":
      return state.view === "app" && state.appId === event.appId
        ? state
        : { ...state, view: "app", shared: null, appId: event.appId }
    case "closeApp":
      return state.view === "app"
        ? { ...state, view: "tasks", shared: null, appId: null }
        : state
    case "appRemoved":
      return state.view === "app" && state.appId === event.appId
        ? { ...state, view: "tasks", shared: null, appId: null }
        : state
  }
}

function sameOpen(held: SharedOpen | null, next: SharedOpen | null): boolean {
  return held === null || next === null
    ? held === next
    : held.kind === next.kind && held.id === next.id && held.gatewayId === next.gatewayId
}

export interface PageOpening extends TrailPlace {
  readonly event: SidebarViewEvent
}

export function pageOpening(state: SidebarViewState): PageOpening | null {
  const event = openingEvent(state)
  return event && { key: `page:${JSON.stringify(event)}`, event }
}

function openingEvent(state: SidebarViewState): SidebarViewEvent | null {
  switch (state.view) {
    case "tasks":
      return null
    case "places":
      return { type: "pick", place: state.place }
    case "shared":
      return { type: "showShared", open: state.shared }
    case "library":
      return { type: "showLibrary" }
    case "handoffs":
      return { type: "showHandoffs" }
    case "app":
      return state.appId === null ? null : { type: "showApp", appId: state.appId }
  }
}

export function pageStanding(
  { event }: PageOpening,
  mountedAppIds: readonly string[] | undefined,
): PlaceStanding {
  return event.type === "showApp" && mountedAppIds?.includes(event.appId) === false
    ? "gone"
    : "away"
}

export type PageKeyRole = "acts" | "declined" | "asks" | "leaves"

const pageKeyRoles: Readonly<Record<string, PageKeyRole>> = {
  toggleSidebar: "acts",
  goBack: "acts",
  goForward: "acts",
  togglePanel: "declined",
  toggleSessionList: "declined",
  switcher: "asks",
  openBeside: "asks",
}

export interface PageKeyContext {
  readonly sessionList: boolean
}

export function pageKey(command: string, context: PageKeyContext): PageKeyRole {
  if (command === "search" && !context.sessionList) return "asks"
  return Object.hasOwn(pageKeyRoles, command) ? pageKeyRoles[command] : "leaves"
}
