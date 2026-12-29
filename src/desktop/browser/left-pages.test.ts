import { expect, it } from "vitest"
import { LeftPages } from "./left-pages"

const page = (url: string) => ({ url, image: `picture of ${url}`, color: null })

it("[BROWTAB-008|unit|newest] keeps the pictures of the pages let go last, a fixed number", () => {
  const pages = new LeftPages(2)
  const [a, b, c] = [{}, {}, {}]
  pages.keep(a, page("a"))
  pages.keep(b, page("b"))
  pages.keep(a, page("a"))
  pages.keep(c, page("c"))
  expect([a, b, c].map((owner, id) => pages.of(owner, "abc"[id]) !== null)).toEqual([
    true,
    false,
    true,
  ])
})

it("[BROWTAB-008|unit|address] gives a picture only for its own address, and none once forgotten", () => {
  const pages = new LeftPages()
  const [a, b] = [{}, {}]
  pages.keep(a, page("a"))
  pages.keep(b, page("b"))
  expect(pages.of(a, "b")).toBeNull()
  pages.keep(a, null)
  expect(pages.of(a, "a")).toBeNull()
  pages.keep(a, page("a"))
  pages.forget(a)
  expect(pages.of(a, "a")).toBeNull()
  pages.clear()
  expect(pages.of(b, "b")).toBeNull()
})
