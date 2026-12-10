/**
 * A request, from outside the sidebar, to show one of its places: a
 * notice's click, say. The sidebar's view (`ui/chrome/sidebar-view.tsx`)
 * hears it and picks the place.
 */
import { sidebarPlaces, type SidebarPlaceId } from "../model/sidebar-view"

const OPEN_PLACE_EVENT = "nessa-open-place"

/** The window event that asks for `place`. */
export function openPlaceEvent(place: SidebarPlaceId): CustomEvent<SidebarPlaceId> {
  return new CustomEvent(OPEN_PLACE_EVENT, { detail: place })
}

/** The place `event` asks for, or null when it asks for none this window has. */
export function placeToOpen(event: Event): SidebarPlaceId | null {
  if (event.type !== OPEN_PLACE_EVENT || !(event instanceof CustomEvent)) return null
  return sidebarPlaces.find((place) => place.id === event.detail)?.id ?? null
}

/** The event name the sidebar listens on. */
export const openPlaceEventName = OPEN_PLACE_EVENT
