/**
 * What the sidebar shows: Tasks — the layout's own sidebar, where a person
 * talks to agents — or Places, one row for each place beside the workspace,
 * with the chosen place's page over the content beside the sidebar. nessa's
 * mark at the sidebar's foot flips between the two
 * (`ui/chrome/sidebar-view.tsx`).
 *
 * This reducer is the one owner of the choice. Every way in or out is an
 * event here, so the sidebar, the cover and the keys read one fact. The
 * place is kept while Tasks shows, so flipping back opens the place left.
 */

/** The places, in the order the Places view lists them. */
export const sidebarPlaces = [{ id: "devices", name: "Devices" }] as const

export type SidebarPlaceId = (typeof sidebarPlaces)[number]["id"]

export interface SidebarViewState {
  readonly view: "tasks" | "places"
  /** The place Places shows; kept while Tasks shows. */
  readonly place: SidebarPlaceId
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
   * a new channel; or its columns changed: the panel shown, hidden or
   * expanded, a column folded. What it shows is under the place's page, so
   * Tasks comes back to show it.
   */
  | { readonly type: "workspaceMoved" }

export const initialSidebarView: SidebarViewState = {
  view: "tasks",
  place: sidebarPlaces[0].id,
}

export function nextSidebarView(
  state: SidebarViewState,
  event: SidebarViewEvent,
): SidebarViewState {
  switch (event.type) {
    case "flip":
      return { ...state, view: state.view === "tasks" ? "places" : "tasks" }
    case "pick":
      return state.view === "places" && state.place === event.place
        ? state
        : { view: "places", place: event.place }
    case "workspaceMoved":
      return state.view === "tasks" ? state : { ...state, view: "tasks" }
  }
}
