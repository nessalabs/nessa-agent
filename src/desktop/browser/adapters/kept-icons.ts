import type { BookmarksStore } from "../application/bookmarks"
import type { FaviconCache } from "../favicon-cache"
import {
  iconsToKeep,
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
    const stored = (otherwise: SiteIcons) => {
      try {
        return readIcons(storage().getItem(key))
      } catch (cause) {
        console.warn("The bookmarks' icons could not be read", cause)
        return otherwise
      }
    }
    let kept = stored(new Map())
    cache.keep(kept)
    const settle = () => {
      const { status, items } = store.view()
      if (status !== "ready") return
      const wanted = (from: SiteIcons) =>
        iconsToKeep(items, (origin) => cache.seenInTheOpen(origin), from, room)
      if (sameIcons(kept, wanted(kept))) return
      kept = wanted(new Map([...kept, ...stored(kept)]))
      try {
        storage().setItem(key, storedIcons(kept))
      } catch (cause) {
        console.warn("The bookmarks' icons could not be kept", cause)
      }
      cache.keep(kept)
    }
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
