import { storedPreference } from "../adapters/stored-preference"
import type { Chord } from "../model/keyboard"
import {
  changeBookmark,
  parseBookmarks,
  removeBookmark,
  saveBookmark,
  serializeBookmarks,
  type Bookmarks,
  type SavedBookmark,
} from "./model/bookmarks"

export const bookmarkChord: Chord = { code: "KeyB", command: true, shift: true }

const kept = storedPreference<Bookmarks>({
  key: "nessa.browser-bookmarks",
  event: "nessa:browser-bookmarks",
  parse: parseBookmarks,
  serialize: serializeBookmarks,
})

function choose(from: Bookmarks, next: Bookmarks) {
  if (next !== from) kept.choose(next)
}

export const browserBookmarks = {
  save(url: string, title: string | null): SavedBookmark {
    const saved = saveBookmark(kept.current(), { id: crypto.randomUUID(), url, title })
    if (saved.kind === "added") kept.choose(saved.bookmarks)
    return saved
  },
  change(id: string, change: { readonly name?: string; readonly folder?: string }): void {
    const now = kept.current()
    choose(now, changeBookmark(now, id, change))
  },
  remove(id: string): void {
    const now = kept.current()
    choose(now, removeBookmark(now, id))
  },
} as const

export function useBookmarks(): Bookmarks {
  return kept.usePreference()[0]
}
