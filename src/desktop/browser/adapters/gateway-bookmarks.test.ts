import { describe, expect, it, vi } from "vitest"
import { gatewayBookmarks, type BookmarksClient } from "./gateway-bookmarks"

type Follow = BookmarksClient["window"]["followBookmarks"]
type Asked = Parameters<Follow>[0]
type Part = Awaited<ReturnType<ReturnType<Follow>["next"]>>

const flushed = () => new Promise<void>((done) => setTimeout(done))

function followed() {
  let asked: Asked
  let give: (part: Part) => void = () => undefined
  const timers = new Set<() => void>()
  const heard: string[] = []
  const window = {
    changeBookmark: vi.fn(),
    followBookmarks(options: Asked) {
      asked = options
      return {
        [Symbol.asyncIterator]() {
          return this
        },
        next: () =>
          new Promise<Part>((resolve) => {
            give = resolve
          }),
      }
    },
  }
  gatewayBookmarks({
    connected: () => Promise.resolve({ window } as unknown as BookmarksClient),
    after(_ms, run) {
      timers.add(run)
      return () => timers.delete(run)
    },
    retryMs: 1_000,
  }).follow({
    told: ({ revision }) => heard.push(`told ${revision}`),
    unread: () => heard.push("unread"),
  })
  return {
    heard,
    timers,
    state: (state: "waiting" | "opening" | "live", code?: string) =>
      asked?.onState?.(state, code),
    async told(revision: number) {
      const value = { start: true, changes: [{ revision, items: [] }], more: false }
      give({ done: false, value } as unknown as Part)
      await flushed()
    },
    pass() {
      const due = [...timers]
      timers.clear()
      for (const run of due) run()
    },
  }
}

describe("following the bookmarks at the gateway", () => {
  it("[BOOKMARKPAGE-005|test|a-read-that-keeps-waiting] says so after a moment, once, until they are read", async () => {
    const at = followed()
    await flushed()
    at.state("waiting")
    at.state("opening")
    at.state("waiting", "unavailable")
    expect(at.timers.size).toBe(1)
    expect(at.heard).toEqual([])
    at.pass()
    expect(at.heard).toEqual(["unread"])
    await at.told(1)
    expect(at.heard).toEqual(["unread", "told 1"])
    at.state("live")
    at.state("waiting", "unavailable")
    at.pass()
    expect(at.heard).toEqual(["unread", "told 1", "unread"])
  })

  it("[BOOKMARKPAGE-005|test|a-read-that-keeps-waiting] says nothing when they are read in time", async () => {
    const at = followed()
    await flushed()
    at.state("waiting")
    await at.told(1)
    at.pass()
    expect(at.heard).toEqual(["told 1"])
  })
})
