import { desktopEventBus } from "../../adapters/desktop-event-bus"
import type { SidebarPlaceId } from "../model/sidebar-view"

export function openPlace(place: SidebarPlaceId): void {
  desktopEventBus.emit("open-place", place)
}
