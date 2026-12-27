/**
 * What the sidebar shows: Tasks — the layout's own sidebar, where a person
 * talks to agents — or Places, one row for each place beside the workspace,
 * with the chosen place's page over the content beside the sidebar. nessa's
 * mark at the sidebar's foot flips between the two
 * (`ui/chrome/sidebar-view.tsx`).
 *
 * Places is a screen of its own, not a view inside the chats: the sidebar
 * lists the places and the place's page stands over everything beside it.
 * Work brought in front turns the window back to Tasks, so nothing opens out
 * of sight under the page; the window's columns changing (the sidebar shown,
 * hidden, dragged or folded, the right panel or the list changed by an agent
 * or the window's width) does not, since the page is not made of them
 * (docs/state/services/desktop/workspace/places-screen.md).
 *
 * This reducer is the one owner of the choice. Every way in or out is an
 * event here, and what a window key does on a page is `pageKey`, so the
 * sidebar, the cover, the titlebar and the keys read one fact. The place is
 * kept while Tasks shows, so flipping back opens the place left.
 *
 * Shared with you is a third: the Tasks sidebar, with a page over the content
 * listing what others shared with the person, or one shared issue or project
 * open in it (`shares/`). It is a page like a place's, so whatever moves the workspace
 * closes it the same way.
 */

import type { LibraryOpening } from "../../library/open-library"

/** The places, in the order the Places view lists them. */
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

/** A shared issue, or a shared project, open in Shared with you. */
export interface SharedOpen {
  readonly kind: "issue" | "project"
  readonly id: string
  /** The gateway that shared it, when it is not the window's own. */
  readonly gatewayId?: string
}

export interface SidebarViewState {
  readonly view: "tasks" | "places" | "shared" | "library" | "handoffs" | "app"
  /** The place Places shows; kept while Tasks shows. */
  readonly place: SidebarPlaceId
  /** The shared work open in Shared with you, or null for its list; null on any other view. */
  readonly shared: SharedOpen | null
  readonly appId: string | null
  readonly library?: LibraryOpening
}

export type SidebarViewEvent =
  /** nessa's mark: Tasks to Places, Places to Tasks. */
  | { readonly type: "flip" }
  /** A row in Places. */
  | { readonly type: "pick"; readonly place: SidebarPlaceId }
  /**
   * The workspace was asked to go somewhere — a workspace key or a switcher
   * pick, even one asking for what is already in front — or went somewhere
   * by a notice or an agent: a chat opened or focused, the Agents overview,
   * a new channel. What it shows is under the place's page, so Tasks comes
   * back to show it. A change to the window's columns alone is not this.
   */
  | { readonly type: "workspaceMoved" }
  /** Shared with you: its list (`open` null), or one shared issue or project in it. */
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

/**
 * What a window key does while a page shows (`view` is not Tasks):
 *
 * - `acts`: it does its work and the page stays (the sidebar's key; the
 *   sidebar is part of the Places screen).
 * - `declined`: it does nothing and the page stays (the right panel's and
 *   the session list's keys: neither is on a page, and their buttons are
 *   not drawn there).
 * - `asks`: it opens the switcher and the page stays; the switcher's pick
 *   is what brings work in front (`workspaceMoved`). Asks on Tasks too.
 *   Search is one of these where the layout has no session list to search,
 *   since there it opens the switcher.
 * - `leaves`: every other key acts on the chats, so it turns the window back
 *   to Tasks, where it acted, even when it brings nothing new.
 */
export type PageKeyRole = "acts" | "declined" | "asks" | "leaves"

const pageKeyRoles: Readonly<Record<string, PageKeyRole>> = {
  toggleSidebar: "acts",
  togglePanel: "declined",
  toggleSessionList: "declined",
  switcher: "asks",
  openBeside: "asks",
}

/** What the window has that changes a key's role: search is a jump where no list shows. */
export interface PageKeyContext {
  readonly sessionList: boolean
}

export function pageKey(command: string, context: PageKeyContext): PageKeyRole {
  if (command === "search" && !context.sessionList) return "asks"
  return Object.hasOwn(pageKeyRoles, command) ? pageKeyRoles[command] : "leaves"
}
