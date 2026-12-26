import { validHttpUrl } from "../browser-address"

export interface Bookmark {
  readonly id: string
  readonly url: string
  readonly name: string
  readonly folder: string
}

export type Bookmarks = readonly Bookmark[]

export type SavedBookmark =
  | { readonly kind: "added"; readonly bookmarks: Bookmarks; readonly bookmark: Bookmark }
  | { readonly kind: "held"; readonly bookmark: Bookmark }
  | { readonly kind: "full" }
  | { readonly kind: "notAPage" }

export const firstFolder = "Bookmarks"

export const bookmarkLimits = { count: 1_000, url: 2_048, name: 200, folder: 60 } as const

export const noBookmarks: Bookmarks = []

export function bookmarkAddress(url: string, cloud: string | null | undefined): string {
  return cloud ? "" : url
}

export function canBookmark(url: string): boolean {
  return url.length <= bookmarkLimits.url && validHttpUrl(url) !== null
}

export function bookmarkFor(bookmarks: Bookmarks, url: string): Bookmark | null {
  return bookmarks.find((each) => each.url === url) ?? null
}

function trimmed(text: string, limit: number): string {
  return Array.from(text.trim()).slice(0, limit).join("").trim()
}

export function saveBookmark(
  bookmarks: Bookmarks,
  page: { readonly id: string; readonly url: string; readonly title: string | null },
): SavedBookmark {
  const held = bookmarkFor(bookmarks, page.url)
  if (held) return { kind: "held", bookmark: held }
  if (!canBookmark(page.url)) return { kind: "notAPage" }
  if (bookmarks.length >= bookmarkLimits.count) return { kind: "full" }
  const bookmark: Bookmark = {
    id: page.id,
    url: page.url,
    name: trimmed(page.title ?? "", bookmarkLimits.name) || new URL(page.url).host,
    folder: firstFolder,
  }
  return { kind: "added", bookmark, bookmarks: [...bookmarks, bookmark] }
}

export function changeBookmark(
  bookmarks: Bookmarks,
  id: string,
  change: { readonly name?: string; readonly folder?: string },
): Bookmarks {
  const before = bookmarks.find((each) => each.id === id)
  if (!before) return bookmarks
  const name = trimmed(change.name ?? "", bookmarkLimits.name) || before.name
  const folder = trimmed(change.folder ?? "", bookmarkLimits.folder) || before.folder
  if (name === before.name && folder === before.folder) return bookmarks
  return bookmarks.map((each) => (each === before ? { ...each, name, folder } : each))
}

export function removeBookmark(bookmarks: Bookmarks, id: string): Bookmarks {
  return bookmarks.some((each) => each.id === id)
    ? bookmarks.filter((each) => each.id !== id)
    : bookmarks
}

export function bookmarkFolders(
  bookmarks: Bookmarks,
): readonly { readonly name: string; readonly bookmarks: Bookmarks }[] {
  const folders = new Map<string, Bookmark[]>([[firstFolder, []]])
  for (const each of bookmarks) {
    const folder = folders.get(each.folder)
    if (folder) folder.push(each)
    else folders.set(each.folder, [each])
  }
  return [...folders].map(([name, held]) => ({ name, bookmarks: held }))
}

function text(entry: object, key: string): string {
  const value: unknown = Object.hasOwn(entry, key) ? Reflect.get(entry, key) : undefined
  return typeof value === "string" ? value : ""
}

function parseBookmark(entry: unknown): Bookmark | null {
  if (!entry || typeof entry !== "object") return null
  const id = text(entry, "id")
  const url = text(entry, "url")
  const name = trimmed(text(entry, "name"), bookmarkLimits.name)
  const folder = trimmed(text(entry, "folder"), bookmarkLimits.folder)
  return id && name && folder && canBookmark(url) ? { id, url, name, folder } : null
}

export function parseBookmarks(stored: unknown): Bookmarks {
  if (typeof stored !== "string") return noBookmarks
  let entries: unknown
  try {
    entries = JSON.parse(stored)
  } catch {
    return noBookmarks
  }
  if (!Array.isArray(entries)) return noBookmarks
  const ids = new Set<string>()
  const urls = new Set<string>()
  const kept: Bookmark[] = []
  for (const entry of entries) {
    if (kept.length === bookmarkLimits.count) break
    const bookmark = parseBookmark(entry)
    if (!bookmark || ids.has(bookmark.id) || urls.has(bookmark.url)) continue
    ids.add(bookmark.id)
    urls.add(bookmark.url)
    kept.push(bookmark)
  }
  return kept
}

export function serializeBookmarks(bookmarks: Bookmarks): string {
  return JSON.stringify(bookmarks)
}
