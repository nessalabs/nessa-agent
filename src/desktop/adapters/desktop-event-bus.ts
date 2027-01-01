import type { LibraryOpening } from "../library/open-library"
import type { ShareAsk } from "../publish/ui/share-host"
import type { SettingsOpening } from "../settings/ui/settings-view"
import type { ViewerTarget } from "../workspace/model/decisions-viewer"
import type { SidebarPlaceId } from "../workspace/model/sidebar-view"

export interface DesktopEventMap {
  "show-workspace": undefined
  "open-place": SidebarPlaceId
  "open-app": string
  "open-review": string
  "open-settings": SettingsOpening
  "close-settings": undefined
  "join-organization": { readonly address?: string | undefined }
  "open-library": LibraryOpening
  "open-decisions": ViewerTarget
  "share-artifact": ShareAsk
}

export type DesktopEventName = keyof DesktopEventMap

type DesktopEventListener<K extends DesktopEventName> =
  DesktopEventMap[K] extends undefined
    ? () => void
    : (payload: DesktopEventMap[K]) => void

export interface DesktopEventBus {
  emit<K extends DesktopEventName>(
    ...args: DesktopEventMap[K] extends undefined
      ? [event: K]
      : [event: K, payload: DesktopEventMap[K]]
  ): void
  on<K extends DesktopEventName>(event: K, listener: DesktopEventListener<K>): () => void
}

export function createDesktopEventBus(): DesktopEventBus {
  const listeners = new Map<DesktopEventName, Set<(payload: never) => void>>()

  return {
    emit(event, ...rest) {
      const set = listeners.get(event)
      if (!set) return
      const payload = rest[0] as never
      for (const listener of [...set]) {
        listener(payload)
      }
    },
    on(event, listener) {
      let set = listeners.get(event)
      if (!set) {
        set = new Set()
        listeners.set(event, set)
      }
      const entry = listener as (payload: never) => void
      set.add(entry)
      return () => {
        set.delete(entry)
        if (set.size === 0) listeners.delete(event)
      }
    },
  }
}

export const desktopEventBus = createDesktopEventBus()
