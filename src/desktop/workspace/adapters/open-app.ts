import { desktopEventBus } from "../../adapters/desktop-event-bus"

export function openAppInNessa(appId: string): void {
  desktopEventBus.emit("show-workspace")
  desktopEventBus.emit("open-app", appId)
}
