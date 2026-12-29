import {
  bookmarkFor,
  canBookmark,
  expected,
  heldBy,
  isBookmark,
  plainName,
  topFolderName,
  type Bookmarks,
  type BookmarkStep,
} from "./bookmarks"

export interface WindowBookmark {
  readonly url: string
  readonly name: string
  readonly folder: string
}

export interface CarryLimits {
  readonly steps: number
  readonly bytes: number
  readonly name: number
  readonly address: number
}

const listed = (value: unknown): readonly unknown[] => (Array.isArray(value) ? value : [])

function text(entry: object, key: string): string {
  const value: unknown = Object.hasOwn(entry, key) ? Reflect.get(entry, key) : undefined
  return typeof value === "string" ? value : ""
}

export function windowBookmarks(stored: string | null): readonly WindowBookmark[] {
  let entries: unknown
  try {
    entries = JSON.parse(stored ?? "[]")
  } catch {
    return []
  }
  return listed(entries).flatMap((entry) => {
    if (typeof entry !== "object" || entry === null) return []
    const url = text(entry, "url")
    return url ? [{ url, name: text(entry, "name"), folder: text(entry, "folder") }] : []
  })
}

export function withoutBookmarks(
  stored: string | null,
  urls: readonly string[],
): string | null {
  const gone = new Set(urls)
  const left = windowBookmarks(stored).filter((each) => !gone.has(each.url))
  return left.length === 0 ? null : JSON.stringify(left)
}

const sizeOf = (step: BookmarkStep) =>
  new TextEncoder().encode(JSON.stringify(step)).length + 80

export function carrySteps(
  bookmarks: Bookmarks,
  from: readonly WindowBookmark[],
  limits: CarryLimits,
  newId: () => string,
): { readonly steps: readonly BookmarkStep[]; readonly done: readonly string[] } {
  const steps: BookmarkStep[] = []
  const done: string[] = []
  let now = bookmarks
  let bytes = 0
  const take = (more: readonly BookmarkStep[]) => {
    const size = more.reduce((sum, step) => sum + sizeOf(step), 0)
    if (steps.length + more.length > limits.steps || bytes + size > limits.bytes)
      return false
    bytes += size
    steps.push(...more)
    now = expected(now, more)
    return true
  }
  for (const each of from) {
    if (!canBookmark(each.url, limits.address) || bookmarkFor(now, each.url)) {
      done.push(each.url)
      continue
    }
    const url = new URL(each.url).href
    const named = plainName(each.folder, limits.name)
    const folderName = named === topFolderName ? "" : named
    const held = heldBy(now, null).find(
      (item) => !isBookmark(item) && item.name === folderName,
    )
    const more: BookmarkStep[] = []
    let folder = held?.id ?? null
    if (folderName && !held) {
      folder = newId()
      more.push({
        kind: "add",
        id: folder,
        name: folderName,
        url: null,
        folder: null,
        before: null,
      })
    }
    const name = plainName(each.name, limits.name) || new URL(url).host
    more.push({ kind: "add", id: newId(), name, url, folder, before: null })
    if (!take(more)) break
    done.push(each.url)
  }
  return { steps, done }
}
