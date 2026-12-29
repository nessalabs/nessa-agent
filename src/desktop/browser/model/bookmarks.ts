import { validHttpUrl } from "../browser-address"

export interface BookmarkItem {
  readonly id: string
  readonly name: string
  readonly url: string | null
  readonly folder: string | null
}

export interface Bookmark extends BookmarkItem {
  readonly url: string
}

export type Bookmarks = readonly BookmarkItem[]

export interface BookmarkPlace {
  readonly folder: string | null
  readonly before: string | null
}

export type BookmarkStep =
  | ({
      readonly kind: "add"
      readonly id: string
      readonly name: string
      readonly url: string | null
    } & BookmarkPlace)
  | { readonly kind: "rename"; readonly id: string; readonly name: string }
  | ({ readonly kind: "move"; readonly id: string } & BookmarkPlace)
  | { readonly kind: "delete"; readonly id: string }

export const topFolderName = "Bookmarks"
export const newFolderName = "New folder"

export const noBookmarks: Bookmarks = []

export function isBookmark(item: BookmarkItem): item is Bookmark {
  return item.url !== null
}

export function bookmarkAddress(url: string, cloud: string | null | undefined): string {
  return cloud ? "" : url
}

const kept = (address: string) =>
  address.replace(
    /[\^|`'"<>{}\\]/g,
    (char) => `%${char.charCodeAt(0).toString(16).toUpperCase()}`,
  )

export function sameAddress(one: string, other: string): boolean {
  return one === other || kept(one) === kept(other)
}

export function canBookmark(url: string, longest: number): boolean {
  const address = validHttpUrl(url)
  return address !== null && Array.from(address).length <= longest
}

export function bookmarkFor(bookmarks: Bookmarks, url: string): Bookmark | null {
  const address = validHttpUrl(url)
  if (address === null) return null
  return (
    bookmarks.filter(isBookmark).find((each) => sameAddress(each.url, address)) ?? null
  )
}

export function plainName(text: string, longest: number): string {
  const spaced = text.replace(/\p{Cc}/gu, " ").trim()
  return Array.from(spaced).slice(0, longest).join("").trim()
}

export function itemById(bookmarks: Bookmarks, id: string): BookmarkItem | null {
  return bookmarks.find((each) => each.id === id) ?? null
}

function parents(bookmarks: Bookmarks): ReadonlyMap<string, string | null> {
  return new Map(bookmarks.map((each) => [each.id, each.folder]))
}

function within(
  above: ReadonlyMap<string, string | null>,
  id: string | null,
  ancestor: string,
): boolean {
  for (let at = id; at !== null; at = above.get(at) ?? null)
    if (at === ancestor) return true
  return false
}

export function isWithin(
  bookmarks: Bookmarks,
  id: string | null,
  ancestor: string,
): boolean {
  return within(parents(bookmarks), id, ancestor)
}

export function heldBy(bookmarks: Bookmarks, folder: string | null): Bookmarks {
  return bookmarks.filter((each) => each.folder === folder)
}

export function itemWithAll(bookmarks: Bookmarks, id: string): Bookmarks {
  const above = parents(bookmarks)
  return bookmarks.filter((each) => within(above, each.id, id))
}

export function foldersAbove(
  bookmarks: Bookmarks,
  folder: string | null,
): readonly string[] {
  const above = parents(bookmarks)
  const ids: string[] = []
  for (let at = folder; at !== null; at = above.get(at) ?? null) ids.push(at)
  return ids
}

function foldersHigh(bookmarks: Bookmarks, id: string): number {
  const above = parents(bookmarks)
  const levels = new Map<string, number>()
  for (const item of itemWithAll(bookmarks, id)) {
    if (isBookmark(item)) continue
    const parent = item.id === id ? null : (above.get(item.id) ?? null)
    levels.set(item.id, (parent === null ? 0 : (levels.get(parent) ?? 0)) + 1)
  }
  return Math.max(0, ...levels.values())
}

export function fitsIn(
  bookmarks: Bookmarks,
  id: string | null,
  folder: string | null,
  deep: number,
): boolean {
  const high = id === null ? 1 : foldersHigh(bookmarks, id)
  return high === 0 || foldersAbove(bookmarks, folder).length + high <= deep
}

export function nextTo(bookmarks: Bookmarks, id: string): string | null {
  const item = itemById(bookmarks, id)
  if (!item) return null
  const beside = heldBy(bookmarks, item.folder)
  return beside[beside.indexOf(item) + 1]?.id ?? null
}

export function folderPath(bookmarks: Bookmarks, folder: string | null): string {
  const names: string[] = []
  for (
    let at = folder === null ? null : itemById(bookmarks, folder);
    at !== null;
    at = at.folder === null ? null : itemById(bookmarks, at.folder)
  )
    names.unshift(at.name)
  return names.length === 0 ? topFolderName : names.join(" / ")
}

export interface BookmarkFolder {
  readonly id: string | null
  readonly path: string
  readonly bookmarks: readonly Bookmark[]
}

export function bookmarkFolders(bookmarks: Bookmarks): readonly BookmarkFolder[] {
  const folders = [
    null,
    ...bookmarks.filter((each) => !isBookmark(each)).map((each) => each.id),
  ]
  return folders.map((id) => ({
    id,
    path: folderPath(bookmarks, id),
    bookmarks: heldBy(bookmarks, id).filter(isBookmark),
  }))
}

function placed(
  bookmarks: Bookmarks,
  block: Bookmarks,
  { folder, before }: BookmarkPlace,
): Bookmarks | null {
  const parent = folder === null ? null : itemById(bookmarks, folder)
  if (folder !== null && (parent === null || isBookmark(parent))) return null
  let at = bookmarks.length
  if (before !== null) {
    at = bookmarks.findIndex((each) => each.id === before && each.folder === folder)
    if (at < 0) return null
  } else if (folder !== null) {
    const held = itemWithAll(bookmarks, folder)
    at = bookmarks.indexOf(held[held.length - 1]) + 1
  }
  return [...bookmarks.slice(0, at), ...block, ...bookmarks.slice(at)]
}

function added(
  bookmarks: Bookmarks,
  step: Extract<BookmarkStep, { kind: "add" }>,
): Bookmarks | null {
  const { id, name, url, folder } = step
  if (itemById(bookmarks, id) || (url !== null && bookmarkFor(bookmarks, url)))
    return null
  return placed(bookmarks, [{ id, name, url, folder }], step)
}

function moved(
  bookmarks: Bookmarks,
  step: Extract<BookmarkStep, { kind: "move" }>,
): Bookmarks | null {
  const block = itemWithAll(bookmarks, step.id)
  if (block.length === 0 || step.before === step.id) return null
  if (block.some((each) => each.id === step.folder)) return null
  const [first, ...rest] = block
  const others = bookmarks.filter((each) => !block.includes(each))
  return placed(others, [{ ...first, folder: step.folder }, ...rest], step)
}

function stepped(bookmarks: Bookmarks, step: BookmarkStep): Bookmarks | null {
  switch (step.kind) {
    case "add":
      return added(bookmarks, step)
    case "rename":
      return bookmarks.map((each) =>
        each.id === step.id ? { ...each, name: step.name } : each,
      )
    case "move":
      return moved(bookmarks, step)
    case "delete": {
      const gone = itemWithAll(bookmarks, step.id)
      return bookmarks.filter((each) => !gone.includes(each))
    }
  }
}

export function expected(
  bookmarks: Bookmarks,
  steps: readonly BookmarkStep[],
): Bookmarks {
  return steps.reduce((now, step) => stepped(now, step) ?? now, bookmarks)
}

export function samePlace(
  bookmarks: Bookmarks,
  id: string,
  place: BookmarkPlace,
): boolean {
  const item = itemById(bookmarks, id)
  return (
    item !== null &&
    item.folder === place.folder &&
    (place.before === id || nextTo(bookmarks, id) === place.before)
  )
}

export function neighbours(
  bookmarks: Bookmarks,
  id: string,
): { readonly up: BookmarkPlace | null; readonly down: BookmarkPlace | null } {
  const item = itemById(bookmarks, id)
  if (!item) return { up: null, down: null }
  const { folder } = item
  const beside = heldBy(bookmarks, folder)
  const at = beside.indexOf(item)
  return {
    up: at > 0 ? { folder, before: beside[at - 1].id } : null,
    down: at < beside.length - 1 ? { folder, before: beside[at + 2]?.id ?? null } : null,
  }
}

export interface BookmarkFiling {
  readonly name?: string
  readonly newFolder?: string
}

export function filedSteps(
  bookmarks: Bookmarks,
  id: string,
  filing: BookmarkFiling,
  { name: longest, newId }: { readonly name: number; readonly newId: () => string },
): readonly BookmarkStep[] {
  const item = itemById(bookmarks, id)
  if (!item) return []
  const steps: BookmarkStep[] = []
  const name = plainName(filing.name ?? "", longest)
  if (name && name !== item.name) steps.push({ kind: "rename", id, name })
  const into = plainName(filing.newFolder ?? "", longest)
  if (!into) return steps
  const held = heldBy(bookmarks, null).find(
    (each) => !isBookmark(each) && each.name === into,
  )
  const folder = held?.id ?? newId()
  if (!held)
    steps.push({
      kind: "add",
      id: folder,
      name: into,
      url: null,
      folder: null,
      before: null,
    })
  if (item.folder !== folder) steps.push({ kind: "move", id, folder, before: null })
  return steps
}
