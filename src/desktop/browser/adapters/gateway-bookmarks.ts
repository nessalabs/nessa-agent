import {
  Refusal,
  type BookmarkItem as KeptItem,
  type BookmarkStep as AskedStep,
  type ClientFollows,
  type ClientGroups,
} from "@nessa/client/internal"
import type { BookmarkAnswer, BookmarksPort } from "../application/bookmarks"
import type { BookmarkItem, BookmarkStep } from "../model/bookmarks"

export interface BookmarksClient {
  readonly window: Pick<ClientGroups["window"], "changeBookmark"> &
    Pick<ClientFollows["window"], "followBookmarks">
}

const longestWaitMs = 60_000

const shown = ({ itemId, name, url, folderId }: KeptItem): BookmarkItem => ({
  id: itemId,
  name,
  url: url ?? null,
  folder: folderId ?? null,
})

const place = (folder: string | null, before: string | null) => ({
  ...(folder !== null && { folderId: folder }),
  ...(before !== null && { beforeId: before }),
})

export function askedStep(step: BookmarkStep): AskedStep {
  const itemId = step.id
  switch (step.kind) {
    case "add":
      return {
        kind: "add",
        itemId,
        name: step.name,
        ...(step.url !== null && { url: step.url }),
        ...place(step.folder, step.before),
      }
    case "rename":
      return { kind: "rename", itemId, name: step.name }
    case "move":
      return { kind: "move", itemId, ...place(step.folder, step.before) }
    case "delete":
      return { kind: "delete", itemId }
  }
}

export function gatewayBookmarks(options: {
  readonly connected: () => Promise<BookmarksClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
}): BookmarksPort {
  return {
    follow(follower) {
      let wait = options.retryMs
      let endPatience: (() => void) | undefined
      const settled = () => {
        endPatience?.()
        endPatience = undefined
      }
      const onState = (state: string) => {
        if (state === "waiting")
          endPatience ??= options.after(options.retryMs, () => follower.unread())
      }
      const begin = async (): Promise<void> => {
        try {
          const client = await options.connected()
          let parts: BookmarkItem[] = []
          let revision: number | null = null
          const following = client.window.followBookmarks({ onState })
          for await (const { start, changes, more } of following) {
            if (start) parts = []
            for (const change of changes) {
              parts.push(...change.items.map(shown))
              revision = change.revision
            }
            if (more || revision === null) continue
            wait = options.retryMs
            settled()
            follower.told({ revision, items: parts })
          }
        } catch (cause) {
          console.warn("The bookmarks could not be followed", cause)
          settled()
          follower.unread()
        }
        options.after(wait, () => void begin())
        wait = Math.min(wait * 2, longestWaitMs)
      }
      void begin()
    },
    async change({ requestId, steps, ifRevision }): Promise<BookmarkAnswer> {
      try {
        const client = await options.connected()
        const { revision, held } = await client.window.changeBookmark(
          {
            steps: steps.map(askedStep),
            ...(ifRevision !== undefined && { ifRevision }),
          },
          { requestId },
        )
        return {
          kind: "changed",
          revision,
          held: new Map(held.map((each) => [each.itemId, each.keptId])),
        }
      } catch (cause) {
        return cause instanceof Refusal && cause.applied === "no"
          ? { kind: "refused", code: cause.code }
          : { kind: "unknown" }
      }
    },
  }
}
