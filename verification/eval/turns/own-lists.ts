import { readFileSync } from "node:fs"
import type { BookmarkItem, BookmarkStep } from "@nessa/client/internal"
import type { CheckContext, RecordSourceFactory } from "../src/api.ts"
import { nessaClient } from "../src/index.ts"

export const OWN_LISTS = "turns.own-lists"

export type OwnLists = {
  readonly reminders: readonly (readonly [chat: string, untilMs: number])[]
  readonly bookmarks: readonly BookmarkItem[]
}

export type Repeat = () => Promise<void>

export type Wanted = {
  readonly chats: string[]
  readonly reminders: Map<string, number>
  bookmarks: readonly BookmarkItem[]
  made: number
  repeat: Repeat | undefined
}

const everyWanted = new Map<string, Wanted>()

function wantedIn(directory: string): Wanted {
  const found = everyWanted.get(directory)
  if (found) return found
  const fresh: Wanted = {
    chats: [],
    reminders: new Map(),
    bookmarks: [],
    made: 0,
    repeat: undefined,
  }
  everyWanted.set(directory, fresh)
  return fresh
}

export function wanted({ world }: Pick<CheckContext, "world">): Wanted {
  if (!world.gateway) throw new Error("a person's own lists need a gateway")
  return wantedIn(world.gateway.directory)
}

const inside = (items: readonly BookmarkItem[], id: string): ReadonlySet<string> => {
  const held = new Set([id])
  for (const item of items)
    if (item.folderId !== undefined && held.has(item.folderId)) held.add(item.itemId)
  return held
}

function placed(
  items: readonly BookmarkItem[],
  moving: readonly BookmarkItem[],
  { folderId, beforeId }: BookmarkStep,
): readonly BookmarkItem[] {
  const [first, ...held] = moving
  const { folderId: _, ...rest } = first!
  const block = [folderId === undefined ? rest : { ...rest, folderId }, ...held]
  const end =
    folderId === undefined
      ? items.length
      : items.findLastIndex((item) => inside(items, folderId).has(item.itemId)) + 1
  const at =
    beforeId === undefined ? end : items.findIndex((item) => item.itemId === beforeId)
  return [...items.slice(0, at), ...block, ...items.slice(at)]
}

export function afterStep(
  items: readonly BookmarkItem[],
  step: BookmarkStep,
): readonly BookmarkItem[] {
  const { kind, itemId, name = "", url } = step
  if (kind === "add")
    return placed(items, [{ itemId, name, ...(url === undefined ? {} : { url }) }], step)
  if (kind === "rename")
    return items.map((item) => (item.itemId === itemId ? { ...item, name } : item))
  const held = inside(items, itemId)
  const left = items.filter((item) => !held.has(item.itemId))
  if (kind === "delete") return left
  return placed(
    left,
    items.filter((item) => held.has(item.itemId)),
    step,
  )
}

const DEEPEST_FOLDERS = 8

const level = (items: readonly BookmarkItem[], id: string): number => {
  const folder = items.find((item) => item.itemId === id)?.folderId
  return folder === undefined ? 1 : 1 + level(items, folder)
}

export function roomFor(
  items: readonly BookmarkItem[],
  folder: string,
  moving?: string,
): boolean {
  const held = moving === undefined ? [] : [...inside(items, moving)]
  const tall =
    moving === undefined
      ? 1
      : Math.max(...held.map((id) => level(items, id))) - level(items, moving) + 1
  return level(items, folder) + tall <= DEEPEST_FOLDERS
}

export const isInside = (items: readonly BookmarkItem[], id: string, folder: string) =>
  inside(items, id).has(folder)

export const ownLists: RecordSourceFactory = (gateway) => ({
  records: [OWN_LISTS],
  async rows(record) {
    if (record !== OWN_LISTS) return []
    const { connectWindow } = await nessaClient()
    const client = await connectWindow({
      stage: "ci",
      url: gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "desktop", instance: "eval-records" },
      client: { id: "eval-records", version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: readFileSync(gateway.appTokenFile, "utf8").trim() },
    })
    try {
      const { items } = await client.window.listReminders({})
      const bookmarks = await client.window.listBookmarks({})
      if (bookmarks.next !== undefined)
        throw new Error("the run keeps more bookmarks than one page holds")
      const kept: OwnLists = {
        reminders: items.map(({ sessionId, untilMs = 0 }) => [sessionId, untilMs]),
        bookmarks: bookmarks.items,
      }
      const { reminders, bookmarks: asked } = wantedIn(gateway.directory)
      return [
        { record, key: ["kept"], value: kept },
        {
          record,
          key: ["wanted"],
          value: { reminders: [...reminders], bookmarks: asked } satisfies OwnLists,
        },
      ]
    } finally {
      client.close()
    }
  },
})
