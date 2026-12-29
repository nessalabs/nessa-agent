import { isBookmark, type Bookmarks } from "./bookmarks"

export type SiteIcons = ReadonlyMap<string, string>

export interface IconRoom {
  readonly each: number
  readonly all: number
}

export const originsOf = (bookmarks: Bookmarks): ReadonlySet<string> =>
  new Set(bookmarks.filter(isBookmark).map(({ url }) => new URL(url).origin))

export function iconsToKeep(
  bookmarks: Bookmarks,
  seen: (origin: string) => string | null,
  kept: SiteIcons,
  room: IconRoom,
  held: SiteIcons = new Map(),
): SiteIcons {
  const next = new Map(held)
  let left = room.all
  for (const [origin, icon] of held) left -= origin.length + icon.length
  for (const item of bookmarks) {
    if (!isBookmark(item)) continue
    const { origin } = new URL(item.url)
    if (next.has(origin)) continue
    const icon = [seen(origin), kept.get(origin)].find(
      (each) => each && each.length <= room.each,
    )
    const size = origin.length + (icon?.length ?? 0)
    if (!icon || size > left) continue
    left -= size
    next.set(origin, icon)
  }
  return next
}

export const sameIcons = (one: SiteIcons, other: SiteIcons): boolean =>
  one.size === other.size &&
  [...one].every(([origin, icon]) => other.get(origin) === icon)

export function readIcons(stored: string | null): SiteIcons {
  try {
    const read: unknown = JSON.parse(stored ?? "{}")
    if (typeof read !== "object" || read === null) return new Map()
    return new Map(
      Object.entries(read).filter(
        (each): each is [string, string] =>
          typeof each[1] === "string" && each[1].startsWith("data:image/"),
      ),
    )
  } catch {
    return new Map()
  }
}

export const storedIcons = (icons: SiteIcons): string =>
  JSON.stringify(Object.fromEntries(icons))
