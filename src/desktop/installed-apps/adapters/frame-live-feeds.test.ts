import {
  liveFeedWire,
  type LiveFeedReader,
  type PageLiveTold,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { frameLiveFeeds } from "./frame-live-feeds"

function page() {
  const told: PageLiveTold[] = []
  const opened: { ticket: string; reader: LiveFeedReader; closed: boolean }[] = []
  const feeds = frameLiveFeeds(
    (ticket, reader) => {
      const each = { ticket, reader, closed: false }
      opened.push(each)
      return { close: () => void (each.closed = true) }
    },
    (each) => told.push(each),
  )
  const open = (feed: string) => feeds.heard({ type: "open", feed, ticket: `t-${feed}` })
  return { feeds, told, opened, open }
}

const { feedsOfOne: framesFeeds } = liveFeedWire

describe("the live feeds the window holds for a plugin's page", () => {
  it("[FEED-008|test|page-reads] hands over a packet and waits until the page took it", async () => {
    const { feeds, told, opened, open } = page()
    open("a")
    expect(opened[0]?.ticket).toBe("t-a")
    const packet = Uint8Array.of(1)
    let taken = false
    const done = Promise.resolve(opened[0]?.reader.packet(packet)).then(() => {
      taken = true
    })
    await Promise.resolve()
    expect(told).toEqual([{ type: "packet", feed: "a", packet }])
    expect(taken).toBe(false)
    feeds.heard({ type: "took", feed: "a" })
    await done
    opened[0]?.reader.ended?.("ended")
    expect(told[1]).toEqual({ type: "ended", feed: "a", why: "ended" })
  })

  it("[FEED-008|test|page-leaves] ends every feed when the page leaves, and one it closed", () => {
    const { feeds, opened, open } = page()
    for (const feed of ["a", "b", "c"]) open(feed)
    feeds.heard({ type: "close", feed: "b" })
    expect(opened.map(({ closed }) => closed)).toEqual([false, true, false])
    feeds.end()
    expect(opened.every(({ closed }) => closed)).toBe(true)
  })

  it("[FEED-008|test|page-limit] opens no more than its share, and takes one again once one ended", () => {
    const { told, opened, open } = page()
    for (let feed = 0; feed <= framesFeeds; feed += 1) open(String(feed))
    expect(opened).toHaveLength(framesFeeds)
    expect(told).toEqual([{ type: "ended", feed: String(framesFeeds), why: "busy" }])
    opened[0]?.reader.ended?.("lost")
    open("again")
    expect(opened).toHaveLength(framesFeeds + 1)
  })

  it.each([
    undefined,
    null,
    "open",
    { type: "open", feed: "a" },
    { type: "open", feed: 1, ticket: "t" },
    { type: "open", feed: "", ticket: "t" },
    { type: "open", feed: "a", ticket: "t".repeat(257) },
    { type: "other", feed: "a" },
  ])("[FEED-008|test|page-reads] opens nothing for %j", (said) => {
    const { feeds, told, opened } = page()
    feeds.heard(said)
    expect(opened).toEqual([])
    expect(told).toEqual([])
  })
})
