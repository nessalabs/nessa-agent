import {
  liveFeedWire,
  type OpenedFeed,
  type LiveFeedReader,
  type PageLiveSaid,
  type PageLiveTold,
} from "@nessa/client/internal"

const longestWord = 256

export type OpenFeed = (ticket: string, reader: LiveFeedReader) => OpenedFeed

interface Held {
  readonly feed: OpenedFeed
  taken: () => void
}

export interface FrameLiveFeeds {
  heard(said: unknown): void
  end(): void
}

const isWord = (value: unknown): value is string =>
  typeof value === "string" && value.length > 0 && value.length <= longestWord

function saidOf(value: unknown): PageLiveSaid | undefined {
  const { type, feed, ticket } = (value ?? {}) as Record<string, unknown>
  if (!isWord(feed)) return undefined
  if (type === "open") return isWord(ticket) ? { type, feed, ticket } : undefined
  return type === "took" || type === "close" ? { type, feed } : undefined
}

export function frameLiveFeeds(
  open: OpenFeed,
  tell: (told: PageLiveTold) => void,
): FrameLiveFeeds {
  const held = new Map<string, Held>()

  const opened = (feed: string, ticket: string) => {
    if (held.has(feed)) return
    if (held.size >= liveFeedWire.feedsOfOne)
      return tell({ type: "ended", feed, why: "busy" })
    const each: Held = {
      taken: () => {},
      feed: open(ticket, {
        packet: (packet) => {
          tell({ type: "packet", feed, packet })
          return new Promise<void>((taken) => {
            each.taken = taken
          })
        },
        ended: (why) => {
          held.delete(feed)
          tell({ type: "ended", feed, why })
        },
      }),
    }
    held.set(feed, each)
  }

  return {
    heard: (value) => {
      const said = saidOf(value)
      if (!said) return
      if (said.type === "open") return opened(said.feed, said.ticket)
      const each = held.get(said.feed)
      if (said.type === "took") return each?.taken()
      each?.feed.close()
      held.delete(said.feed)
    },
    end: () => {
      for (const { feed } of held.values()) feed.close()
      held.clear()
    },
  }
}
