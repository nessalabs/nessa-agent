import { expect, it } from "vitest"
import { FaviconCache } from "./favicon-cache"

it("shares within an origin, isolates ports, and evicts the least recently used by bytes", () => {
  const cache = new FaviconCache(80)
  cache.remember("https://a.test", "aaa")
  cache.remember("https://b.test", "bbb")
  expect(cache.lookup("https://a.test/path")).toBe("aaa")
  expect(cache.lookup("https://a.test:8443")).toBeNull()
  cache.remember("https://c.test", "ccc")
  expect(cache.lookup("https://b.test")).toBeNull()
  expect(cache.lookup("https://a.test")).toBe("aaa")
  cache.remember("https://a.test", "x".repeat(50))
  expect(cache.lookup("https://a.test")).toBeNull()
  expect(cache.lookup("https://c.test")).toBe("ccc")
})

it("bounds entry count and clears a replaced or missing icon", () => {
  const cache = new FaviconCache(8192, 2)
  for (const host of ["a", "b", "c"]) cache.remember("https://" + host + ".test", host)
  expect(cache.lookup("https://a.test")).toBeNull()
  cache.remember("https://b.test", "new")
  expect(cache.lookup("https://b.test")).toBe("new")
  cache.remember("https://b.test", null)
  expect(cache.lookup("https://b.test")).toBeNull()
})
