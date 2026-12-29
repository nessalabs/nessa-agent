import {
  fitsIn,
  heldBy,
  isBookmark,
  itemById,
  itemWithAll,
  samePlace,
  type BookmarkItem,
  type BookmarkPlace,
  type Bookmarks,
} from "./bookmarks"

export interface BookmarkRow {
  readonly item: BookmarkItem
  readonly level: number
  readonly open: boolean
}

export function bookmarkRows(
  bookmarks: Bookmarks,
  closed: ReadonlySet<string>,
): readonly BookmarkRow[] {
  const levels = new Map<string | null, number>([[null, 0]])
  const rows: BookmarkRow[] = []
  for (const item of bookmarks) {
    const level = levels.get(item.folder)
    if (level === undefined) continue
    const open = !isBookmark(item) && !closed.has(item.id)
    if (open) levels.set(item.id, level + 1)
    rows.push({ item, level, open })
  }
  return rows
}

export function foundBookmarks(bookmarks: Bookmarks, query: string): Bookmarks {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  return bookmarks.filter((each) => {
    const text = `${each.name} ${each.url ?? ""}`.toLowerCase()
    return words.every((word) => text.includes(word))
  })
}

export interface RowPoint {
  readonly row: number
  readonly down: number
  readonly level: number
}

export type BookmarkDrop = BookmarkPlace & {
  readonly mark:
    | { readonly kind: "into"; readonly id: string }
    | { readonly kind: "gap"; readonly row: number; readonly level: number }
}

const intoFrom = 0.25
const intoTo = 0.75

function gap(
  rows: readonly BookmarkRow[],
  bookmarks: Bookmarks,
  carried: string,
  held: ReadonlySet<string>,
  row: number,
  level: number,
): BookmarkDrop {
  const mine = (at: number) => held.has(rows[at].item.id)
  let above = row - 1
  while (above >= 0 && mine(above)) above--
  let below = row
  while (below < rows.length && mine(below)) below++
  const over = rows[above]
  const under = rows[below]
  if (!over)
    return {
      folder: null,
      before: under?.item.id ?? null,
      mark: { kind: "gap", row, level: 0 },
    }
  const least = under?.level ?? 0
  const most = over.open ? over.level + 1 : over.level
  const at = Math.min(Math.max(level, least), Math.max(least, most))
  if (at > over.level)
    return {
      folder: over.item.id,
      before:
        heldBy(bookmarks, over.item.id).find((each) => each.id !== carried)?.id ?? null,
      mark: { kind: "gap", row, level: at },
    }
  let beside: BookmarkItem = over.item
  for (let up = over.level; up > at; up--)
    beside = itemById(bookmarks, beside.folder ?? "") ?? beside
  const siblings = heldBy(bookmarks, beside.folder).filter((each) => each.id !== carried)
  return {
    folder: beside.folder,
    before: siblings[siblings.indexOf(beside) + 1]?.id ?? null,
    mark: { kind: "gap", row, level: at },
  }
}

export function dropAt(
  rows: readonly BookmarkRow[],
  bookmarks: Bookmarks,
  carried: string,
  { row, down, level }: RowPoint,
  deep: number,
): BookmarkDrop | null {
  const held = new Set(itemWithAll(bookmarks, carried).map((each) => each.id))
  const under = rows[row]
  const inside = under !== undefined && held.has(under.item.id)
  const into = under && !isBookmark(under.item) && !inside
  const drop: BookmarkDrop =
    into && down >= intoFrom && down <= intoTo
      ? {
          folder: under.item.id,
          before: null,
          mark: { kind: "into", id: under.item.id },
        }
      : under
        ? gap(rows, bookmarks, carried, held, down < 0.5 ? row : row + 1, level)
        : gap(rows, bookmarks, carried, held, rows.length, level)
  if (samePlace(bookmarks, carried, drop)) return null
  return fitsIn(bookmarks, carried, drop.folder, deep) ? drop : null
}

export function heldCounts(bookmarks: Bookmarks): ReadonlyMap<string, number> {
  const above = new Map(bookmarks.map((each) => [each.id, each.folder]))
  const counts = new Map<string, number>()
  for (const item of bookmarks) {
    if (!isBookmark(item)) continue
    for (let at = item.folder; at !== null; at = above.get(at) ?? null)
      counts.set(at, (counts.get(at) ?? 0) + 1)
  }
  return counts
}
