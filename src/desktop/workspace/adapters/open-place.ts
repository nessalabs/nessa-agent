import { sidebarPlaces, type SidebarPlaceId } from "../model/sidebar-view"

const OPEN_PLACE_EVENT = "nessa-open-place"

export function openPlaceEvent(place: SidebarPlaceId): CustomEvent<SidebarPlaceId> {
  return new CustomEvent(OPEN_PLACE_EVENT, { detail: place })
}

export function placeToOpen(event: Event): SidebarPlaceId | null {
  if (event.type !== OPEN_PLACE_EVENT || !(event instanceof CustomEvent)) return null
  return sidebarPlaces.find((place) => place.id === event.detail)?.id ?? null
}

export const openPlaceEventName = OPEN_PLACE_EVENT
