import { expect, it } from "vitest"
import type { LiveFeedEnd, LiveFeedReader } from "../ports/live-feeds.js"
import { heldLiveFeeds } from "./held-live-feeds.js"

function held() {
  const closers = new Set<() => void>()
  const readers: LiveFeedReader[] = []
  const closed: string[] = []
  const ends: LiveFeedEnd[] = []
  const feeds = heldLiveFeeds(
    {
      onClose: (handler) => {
        closers.add(handler)
        return () => closers.delete(handler)
      },
    },
    (ticket, reader) => {
      readers.push(reader)
      return { close: () => void closed.push(ticket) }
    },
  )
  const open = (ticket: string) =>
    feeds.open(ticket, { packet: () => {}, ended: (why) => void ends.push(why) })
  const close = () => [...closers].forEach((handler) => handler())
  return { open, close, closers, readers, closed, ends }
}

it("[FEED-007|test|client-closes] ends every open feed when its client closes, and says so once", () => {
  const all = held()
  all.open("one")
  all.open("two")
  all.close()
  expect(all.closed).toEqual(["one", "two"])
  expect(all.ends).toEqual(["lost", "lost"])
  all.close()
  expect(all.ends).toEqual(["lost", "lost"])
})

it("[FEED-007|test|client-closes] holds on to no feed that is over", () => {
  const all = held()
  all.open("left").close()
  all.open("ended")
  all.readers[1]?.ended?.("ended")
  expect(all.closers.size).toBe(0)
  all.close()
  expect(all.closed).toEqual(["left"])
  expect(all.ends).toEqual(["ended"])
})

it("[FEED-007|test|client-closes] tells no end that comes after its own", () => {
  const all = held()
  all.open("left").close()
  all.readers[0]?.ended?.("lost")
  expect(all.ends).toEqual([])
  all.open("closed")
  all.close()
  all.readers[1]?.ended?.("lost")
  expect(all.ends).toEqual(["lost"])
})
