import { afterEach, expect, it, vi } from "vitest"
import {
  createBookmarks,
  type BookmarkAnswer,
  type BookmarkFollower,
} from "../application/bookmarks"
import { FaviconCache } from "../favicon-cache"
import type { Bookmarks } from "../model/bookmarks"
import { withKeptIcons } from "./kept-icons"
import { bookmarksInMemory } from "./window-bookmarks"

const icon = (name: string) => `data:image/png;base64,${name}`
const url = "https://a.test/page"

function disk() {
  const held = new Map<string, string>()
  return {
    held,
    getItem: (key: string) => held.get(key) ?? null,
    setItem: (key: string, value: string) => void held.set(key, value),
  }
}

function opened(storage: ReturnType<typeof disk>, urls: readonly string[]) {
  const cache = new FaviconCache()
  const items = urls.map((each, at) => ({
    id: `${at}`,
    name: each,
    url: each,
    folder: null,
  }))
  const store = withKeptIcons(bookmarksInMemory(items), cache, () => storage)
  store.subscribe(() => undefined)
  return { cache, store }
}

function withGateway(storage: ReturnType<typeof disk>, items: Bookmarks) {
  const cache = new FaviconCache()
  const { limits, newId } = bookmarksInMemory()
  let gateway: BookmarkFollower | undefined
  let answer: (said: BookmarkAnswer) => void = () => undefined
  const store = withKeptIcons(
    createBookmarks({
      port: {
        follow(follower) {
          gateway = follower
          follower.told({ revision: 1, items })
        },
        change: () => new Promise((resolve) => (answer = resolve)),
      },
      limits,
      newId,
      after: () => () => undefined,
      retryMs: 0,
      notKept: () => undefined,
    }),
    cache,
    () => storage,
  )
  store.subscribe(() => undefined)
  return {
    cache,
    store,
    refuse: () => answer({ kind: "refused", code: "unavailable" }),
    lost: () => gateway?.unread(),
    told: (revision: number, now: Bookmarks) => gateway?.told({ revision, items: now }),
  }
}

const saved = (...urls: readonly string[]): Bookmarks =>
  urls.map((each, at) => ({ id: `${at}`, name: each, url: each, folder: null }))

afterEach(() => vi.restoreAllMocks())

it("[BROWSERMARK-011|test|there-after-a-restart] has a visited site's icon after a restart", async () => {
  const storage = disk()
  const first = opened(storage, [url])
  await vi.waitFor(() => expect(first.store.view().status).toBe("ready"))
  first.cache.remember("https://a.test/other", icon("a"))
  first.cache.remember("https://not-saved.test/", icon("n"))
  const second = opened(storage, [url])
  expect(second.cache.peek(url)).toBe(icon("a"))
  expect(second.cache.peek("https://not-saved.test/")).toBeNull()
})

it("[BROWSERMARK-011|test|gone-with-the-last-bookmark] forgets the icon with the bookmark", async () => {
  const storage = disk()
  const first = opened(storage, [url])
  await vi.waitFor(() => expect(first.store.view().status).toBe("ready"))
  first.cache.remember(url, icon("a"))
  const second = opened(storage, [])
  await vi.waitFor(() => expect(second.store.view().status).toBe("ready"))
  await vi.waitFor(() => expect(second.cache.peek(url)).toBeNull())
  expect([...storage.held.values()]).toEqual(["{}"])
})

it("[BROWSERMARK-011|test|a-private-visit-keeps-nothing] keeps nothing from a private visit", async () => {
  const storage = disk()
  const { cache, store } = opened(storage, [url])
  await vi.waitFor(() => expect(store.view().status).toBe("ready"))
  cache.remember(url, icon("p"), true)
  expect(cache.peek(url)).toBe(icon("p"))
  expect(storage.held.size).toBe(0)
})

it("[BROWSERMARK-011|test|two-windows] keeps what another window kept", async () => {
  const storage = disk()
  const urls = [url, "https://b.test/"]
  const one = opened(storage, urls)
  const two = opened(storage, urls)
  await vi.waitFor(() => expect(two.store.view().status).toBe("ready"))
  one.cache.remember(url, icon("a"))
  two.cache.remember("https://b.test/", icon("b"))
  const third = opened(storage, urls)
  expect([third.cache.peek(url), third.cache.peek("https://b.test/")]).toEqual([
    icon("a"),
    icon("b"),
  ])
})

it("[BROWSERMARK-011|test|kept-by-a-window-now-closed] forgets an icon another window kept", async () => {
  const storage = disk()
  const one = opened(storage, [url])
  const two = opened(storage, [url])
  one.cache.remember(url, icon("a"))
  expect(storage.held.size).toBe(1)
  two.store.change([{ kind: "delete", id: "0" }])
  await vi.waitFor(() => expect([...storage.held.values()]).toEqual(["{}"]))
})

it("[BROWSERMARK-011|test|a-window-behind-the-others] leaves icons of bookmarks it has not heard of", async () => {
  const storage = disk()
  const behind = opened(storage, [url])
  const ahead = opened(storage, [url, "https://b.test/"])
  ahead.cache.remember("https://b.test/", icon("b"))
  behind.cache.remember(url, icon("a"))
  const next = opened(storage, [url, "https://b.test/"])
  expect(next.cache.peek("https://b.test/")).toBe(icon("b"))
  expect(next.cache.peek(url)).toBe(icon("a"))
})

it("[BROWSERMARK-011|test|storage-that-refuses] still shows icons when the storage refuses", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => undefined)
  const refuses = () => {
    throw new Error("full")
  }
  const { cache, store } = opened({ ...disk(), getItem: refuses, setItem: refuses }, [
    url,
  ])
  await vi.waitFor(() => expect(store.view().status).toBe("ready"))
  cache.remember(url, icon("a"))
  expect(cache.peek(url)).toBe(icon("a"))
})

it("[BROWSERMARK-011|test|a-refused-deletion] keeps the icon when deleting the bookmark is refused", async () => {
  const storage = disk()
  opened(storage, [url]).cache.remember(url, icon("a"))
  const { cache, store, refuse } = withGateway(storage, saved(url))
  store.change([{ kind: "delete", id: "0" }])
  expect(store.view().items).toEqual([])
  refuse()
  await vi.waitFor(() => expect(store.view().items).toHaveLength(1))
  expect(cache.peek(url)).toBe(icon("a"))
  expect(opened(storage, [url]).cache.peek(url)).toBe(icon("a"))
})

it("[BROWSERMARK-011|test|a-window-without-a-connection] changes nothing until its list is current again", () => {
  const storage = disk()
  const other = "https://b.test/"
  opened(storage, [url]).cache.remember(url, icon("a"))
  const away = withGateway(storage, saved(url, other))
  away.lost()
  withGateway(storage, saved(other))
  expect([...storage.held.values()]).toEqual(["{}"])
  away.cache.remember(other, icon("b"))
  away.cache.remember(url, icon("a"))
  expect([...storage.held.values()]).toEqual(["{}"])
  away.told(2, saved(other))
  expect(withGateway(storage, saved(other)).cache.peek(other)).toBe(icon("b"))
  expect([...storage.held.values()].join()).not.toContain("a.test")
})

it("[BROWSERMARK-011|test|its-own-copy-is-only-shown] never writes back an icon another window removed", () => {
  const storage = disk()
  const other = "https://b.test/"
  opened(storage, [url]).cache.remember(url, icon("a"))
  const behind = withGateway(storage, saved(url, other))
  withGateway(storage, saved(other))
  behind.cache.remember(other, icon("b"))
  expect([...storage.held.values()].join()).not.toContain("a.test")
})
