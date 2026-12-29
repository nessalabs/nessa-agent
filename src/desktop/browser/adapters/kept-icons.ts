import type { BookmarksStore } from "../application/bookmarks"
import type { FaviconCache } from "../favicon-cache"
import type { Bookmarks } from "../model/bookmarks"
import {
  iconsToKeep,
  originsOf,
  readIcons,
  sameIcons,
  storedIcons,
  type IconRoom,
  type SiteIcons,
} from "../model/bookmark-icons"

const key = "nessa.bookmark-icons"

const room: IconRoom = { each: 32 * 1024, all: 512 * 1024 }

export function withKeptIcons(
  store: BookmarksStore,
  cache: FaviconCache,
  storage: () => Pick<Storage, "getItem" | "setItem"> = () => window.localStorage,
): BookmarksStore {
  let started = false
  const start = () => {
    if (started) return
    started = true
    let kept: SiteIcons = new Map()
    let read: { readonly raw: string | null; readonly icons: SiteIcons } | null = null
    const onDisk = (): SiteIcons | null => {
      try {
        const raw = storage().getItem(key)
        if (read?.raw !== raw || read === null) read = { raw, icons: readIcons(raw) }
        return read.icons
      } catch (cause) {
        console.warn("The bookmarks' icons could not be read", cause)
        return null
      }
    }
    const take = (icons: SiteIcons) => {
      if (sameIcons(kept, icons)) return
      kept = icons
      cache.keep(icons)
    }
    let settled: Bookmarks | null = null
    const settle = () => {
      const items = store.confirmed()
      if (items === null || store.view().status !== "ready") return
      const arrived = items !== settled
      settled = items
      const stored = onDisk()
      const here = originsOf(items)
      const ofOtherWindows = [...(stored ?? [])].filter(([origin]) => !here.has(origin))
      const next = iconsToKeep(
        items,
        (origin) => cache.seenInTheOpen(origin),
        stored ?? kept,
        room,
        arrived ? undefined : new Map(ofOtherWindows),
      )
      if (stored && !sameIcons(stored, next))
        try {
          storage().setItem(key, storedIcons(next))
        } catch (cause) {
          console.warn("The bookmarks' icons could not be kept", cause)
        }
      take(next)
    }
    take(onDisk() ?? kept)
    store.subscribe(settle)
    cache.subscribe(settle)
  }
  return {
    ...store,
    subscribe(listener) {
      start()
      return store.subscribe(listener)
    },
  }
}
