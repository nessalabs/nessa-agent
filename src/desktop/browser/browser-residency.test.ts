import { expect, it, vi } from "vitest"
import { BrowserResidency } from "./browser-residency"

const room = 1_000
const settled = () => Promise.resolve()
const views = (count: number) => Array.from({ length: count }, () => vi.fn())
const gone = (all: ReturnType<typeof views>) =>
  all.flatMap((view, id) => (view.mock.calls.length > 0 ? [id] : []))

function pool(used: readonly number[], process = (id: number) => id) {
  const pages = new BrowserResidency()
  const all = views(used.length)
  const weigh = (view: () => void, process: number, used: number, audible = false) =>
    pages.weigh(view, { memory: { process, used, room }, audible })
  all.forEach((view, id) => {
    pages.attach(view)
    weigh(view, process(id), used[id] ?? 0)
  })
  return { pages, all, weigh }
}

it("[BROWTAB-003|unit|room] keeps every hidden page that fits, however many", async () => {
  vi.useFakeTimers()
  const { pages, all } = pool(Array.from({ length: 50 }, () => 20))
  for (const view of all) pages.visibility(view, false)
  vi.advanceTimersByTime(24 * 60 * 60_000)
  expect(vi.getTimerCount()).toBe(0)
  vi.useRealTimers()
  await settled()
  expect(gone(all)).toEqual([])
})

it("[BROWTAB-003|unit|over] lets go of the page hidden longest once they no longer fit", async () => {
  const { pages, all, weigh } = pool([400, 400, 400, 900])
  for (const view of all.slice(0, 2)) pages.visibility(view, false)
  pages.visibility(all[0], true)
  pages.visibility(all[0], false)
  await settled()
  expect(gone(all)).toEqual([])
  pages.visibility(all[2], false)
  await settled()
  expect(gone(all)).toEqual([1])
  weigh(all[2], 2, 700)
  await settled()
  expect(gone(all)).toEqual([0, 1])
})

it("[BROWTAB-003|unit|last-left] keeps the page left last, however large, and never lets a shown one go", async () => {
  const { pages, all, weigh } = pool([5_000, 5_000])
  pages.visibility(all[0], false)
  weigh(all[0], 0, 9_000)
  await settled()
  expect(gone(all)).toEqual([])
  pages.visibility(all[1], false)
  await settled()
  expect(gone(all)).toEqual([0])
})

it("[BROWTAB-003|unit|shared] counts a shared process once, and not while a shown page uses it", async () => {
  const { pages, all, weigh } = pool([600, 600, 600], () => 7)
  pages.visibility(all[0], false)
  pages.visibility(all[1], false)
  weigh(all[1], 7, 2_000)
  await settled()
  expect(gone(all)).toEqual([])
  weigh(all[1], 7, 600)
  weigh(all[0], 7, 600)
  pages.visibility(all[2], false)
  await settled()
  expect(gone(all)).toEqual([])
})

it("[BROWTAB-003|unit|shared-with-last] keeps a page whose going would free nothing", async () => {
  const { pages, all } = pool([600, 2_000, 2_000], (id) => Math.min(id, 1))
  for (const view of all) pages.visibility(view, false)
  await settled()
  expect(gone(all)).toEqual([0])
})

it("[BROWTAB-003|unit|switch] never lets go of the page a switch is about to show", async () => {
  const { pages, all } = pool([600, 600])
  pages.visibility(all[1], false)
  await settled()
  pages.visibility(all[0], false)
  pages.visibility(all[1], true)
  await settled()
  expect(gone(all)).toEqual([])
  pages.visibility(all[1], false)
  await settled()
  expect(gone(all)).toEqual([0])
})

it("[BROWTAB-003|unit|playing] keeps a page that plays sound, and lets the next one go", async () => {
  const { pages, all, weigh } = pool([600, 600, 600])
  weigh(all[0], 0, 600, true)
  for (const view of all) pages.visibility(view, false)
  await settled()
  expect(gone(all)).toEqual([1])
})

it("[BROWTAB-003|unit|unmeasured] keeps ten hidden pages where memory cannot be read", async () => {
  const pages = new BrowserResidency()
  const all = views(12)
  for (const view of all) pages.attach(view)
  for (const view of all.slice(0, 10)) pages.visibility(view, false)
  await settled()
  expect(gone(all)).toEqual([])
  pages.release(all[3])
  pages.visibility(all[10], false)
  await settled()
  expect(gone(all)).toEqual([])
  pages.visibility(all[11], false)
  await settled()
  expect(gone(all)).toEqual([0])
})

async function leaving() {
  const { pages, all, weigh } = pool([])
  const park = vi.fn()
  const last = vi.fn()
  let said = () => {}
  const farewell = vi.fn(() => new Promise<void>((done) => (said = done)))
  pages.attach(park, true, farewell)
  pages.attach(last)
  weigh(park, 0, 900)
  weigh(last, 1, 900)
  pages.visibility(park, false)
  pages.visibility(last, false)
  await settled()
  expect(farewell).toHaveBeenCalledTimes(1)
  expect(park).not.toHaveBeenCalled()
  const end = async () => {
    said()
    await settled()
    await settled()
  }
  return { pages, all, weigh, park, last, end }
}

it("[BROWTAB-008|unit|farewell] lets a page go once its farewell is done, and asks for it once", async () => {
  const { pages, weigh, park, last, end } = await leaving()
  weigh(park, 0, 950)
  await settled()
  await end()
  expect(park).toHaveBeenCalledTimes(1)
  expect(last).not.toHaveBeenCalled()
  pages.visibility(park, true)
})

it.each([
  [
    "shown again",
    (at: Awaited<ReturnType<typeof leaving>>) => at.pages.visibility(at.park, true),
  ],
  [
    "shown and left again",
    (at: Awaited<ReturnType<typeof leaving>>) => {
      at.pages.visibility(at.park, true)
      at.pages.visibility(at.park, false)
    },
  ],
  [
    "playing sound",
    (at: Awaited<ReturnType<typeof leaving>>) => at.weigh(at.park, 0, 900, true),
  ],
  ["closed", (at: Awaited<ReturnType<typeof leaving>>) => at.pages.release(at.park)],
  [
    "the last one left",
    (at: Awaited<ReturnType<typeof leaving>>) => at.pages.visibility(at.last, true),
  ],
])(
  "[BROWTAB-008|unit|stays] keeps a page that is %s during its farewell",
  async (_, during) => {
    const at = await leaving()
    during(at)
    await at.end()
    expect(at.park).not.toHaveBeenCalled()
  },
)
