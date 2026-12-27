import type { LiveFeeds } from "../ports/live-feeds.js"
import {
  pageMessages,
  type PageLiveSaid,
  type PageLiveTold,
} from "../protocol/page-messages.js"
import { liveReading, type LiveReading } from "./live-reading.js"
import type { PageLink } from "./page-link.js"

export function pageLiveFeeds(link: PageLink): LiveFeeds {
  const feeds = new Map<string, LiveReading>()
  const say = (said: PageLiveSaid) => link.tell(pageMessages.live, said)
  link.hear(pageMessages.live, (params) => {
    const told = params as PageLiveTold
    const reading = feeds.get(told.feed)
    if (told.type === "packet") return reading?.packet(told.packet)
    feeds.delete(told.feed)
    reading?.ended(told.why)
  })
  return {
    open: (ticket, reader) => {
      const feed = link.newId()
      const reading = liveReading(reader, {
        took: () => {
          if (feeds.has(feed)) say({ type: "took", feed })
        },
        close: () => {
          if (feeds.delete(feed)) say({ type: "close", feed })
        },
      })
      feeds.set(feed, reading)
      say({ type: "open", feed, ticket })
      return { close: reading.leave }
    },
  }
}
