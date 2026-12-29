import { useSyncExternalStore } from "react"
import type { Chord } from "../model/keyboard"
import type { BookmarksStore, BookmarksView } from "./application/bookmarks"
import { useBrowserRuntime } from "./browser-runtime"

export const bookmarkChord: Chord = { code: "KeyB", command: true, shift: true }

export function useBookmarks(): BookmarksView & { readonly store: BookmarksStore } {
  const { bookmarks: store } = useBrowserRuntime()
  const view = useSyncExternalStore(store.subscribe, store.view)
  return { ...view, store }
}
