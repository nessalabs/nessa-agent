import { bookmarkBounds } from "@nessa/client/internal"
import {
  createBookmarks,
  type BookmarkLimits,
  type BookmarksStore,
  type WindowStore,
} from "../application/bookmarks"
import { browserFavicons } from "../favicon-cache"
import type { Bookmarks } from "../model/bookmarks"
import { withoutBookmarks } from "../model/window-bookmarks"
import { gatewayBookmarks, type BookmarksClient } from "./gateway-bookmarks"
import { withKeptIcons } from "./kept-icons"
import { sampleBookmarks } from "./sample-bookmarks"

const limits: BookmarkLimits = {
  steps: bookmarkBounds.stepsAtOnce,
  foldersDeep: bookmarkBounds.foldersDeep,
  bytes: 48 * 1024,
  name: bookmarkBounds.nameCharacters,
  address: bookmarkBounds.addressCharacters,
}

const oldKey = "nessa.browser-bookmarks"

const oldStore: WindowStore = {
  read() {
    try {
      return window.localStorage.getItem(oldKey)
    } catch {
      return null
    }
  },
  forget(urls) {
    try {
      const left = withoutBookmarks(window.localStorage.getItem(oldKey), urls)
      if (left === null) window.localStorage.removeItem(oldKey)
      else window.localStorage.setItem(oldKey, left)
    } catch (cause) {
      console.warn("The bookmarks carried over could not be removed here", cause)
    }
  },
}

const refusals: Readonly<Record<string, string>> = {
  invalid_request: "Nessa can’t keep that address.",
  bookmark_not_found: "It was removed in the meantime.",
  bookmark_folder_not_found: "Its folder was removed in the meantime.",
  bookmark_place_gone: "The bookmarks changed in the meantime.",
  bookmark_too_deep: "Folders can’t go any deeper than that.",
  bookmarks_full: "Nessa can’t keep more bookmarks than you have. Remove one first.",
  bookmark_folders_full: "Nessa can’t keep more folders than you have. Remove one first.",
}

const notKept = (code: string | null) => ({
  key: "bookmarks:not-kept",
  title: "Couldn’t change your bookmarks",
  body:
    code !== null && Object.hasOwn(refusals, code)
      ? refusals[code]
      : "Try again in a moment.",
})

export function windowBookmarksStore(options: {
  readonly connected: (() => Promise<BookmarksClient>) | undefined
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
  readonly newId: () => string
  readonly raise: (failure: { key: string; title: string; body: string }) => void
}): BookmarksStore {
  const { connected } = options
  const store = createBookmarks({
    port: connected ? gatewayBookmarks({ ...options, connected }) : sampleBookmarks(),
    limits,
    newId: options.newId,
    after: options.after,
    retryMs: options.retryMs,
    notKept: (code) => options.raise(notKept(code)),
    fromWindow: connected ? oldStore : { read: oldStore.read, forget: () => undefined },
  })
  return withKeptIcons(store, browserFavicons)
}

export function bookmarksInMemory(first?: Bookmarks): BookmarksStore {
  return createBookmarks({
    port: sampleBookmarks(first),
    limits,
    newId: () => crypto.randomUUID(),
    after: () => () => undefined,
    retryMs: 0,
    notKept: () => undefined,
  })
}
