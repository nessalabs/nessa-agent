import { expect, it } from "vitest"
import { stepTabPages, type TabPageEvent, type TabPages } from "./tab-pages"

function mulberry32(seed: number) {
  return () => {
    seed |= 0
    seed = (seed + 0x6d2b79f5) | 0
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

it("keeps a tab's picture, sound and address only from its latest page", () => {
  const urls = ["https://a.test/", "https://b.test/"]
  for (let seed = 1; seed <= 200; seed += 1) {
    const random = mulberry32(seed)
    const pick = <T>(list: readonly T[]) => list[Math.floor(random() * list.length)]!
    let pages: TabPages = new Map()
    const truth = new Map<string, { url: string; audible: boolean }>()
    for (let step = 0; step < 40; step += 1) {
      const tab = pick(["x", "y"])
      const choice = random()
      let event: TabPageEvent
      if (choice < 0.4) {
        event = { kind: "moved", tab, url: pick(urls), audible: random() < 0.5 }
        truth.set(tab, { url: event.url, audible: event.audible })
      } else if (choice < 0.8)
        event = { kind: "pictured", tab, picture: { url: pick(urls), image: `i${step}` } }
      else {
        event = { kind: "gone", tab }
        truth.delete(tab)
      }
      pages = stepTabPages(pages, event)
      for (const [id, page] of pages) {
        expect(truth.get(id)).toEqual({ url: page.url, audible: page.audible })
        if (page.picture) expect(page.picture.url).toBe(page.url)
      }
      for (const id of truth.keys()) expect(pages.has(id)).toBe(true)
    }
  }
})

it("drops the picture and speaker when the page goes away", () => {
  let pages: TabPages = new Map()
  pages = stepTabPages(pages, {
    kind: "moved",
    tab: "x",
    url: "https://a.test/",
    audible: true,
  })
  pages = stepTabPages(pages, {
    kind: "pictured",
    tab: "x",
    picture: { url: "https://a.test/", image: "i" },
  })
  expect(pages.get("x")?.picture?.image).toBe("i")
  pages = stepTabPages(pages, { kind: "gone", tab: "x" })
  expect(pages.has("x")).toBe(false)
})
