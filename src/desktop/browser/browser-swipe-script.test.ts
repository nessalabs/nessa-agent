// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { beforeEach, expect, it } from "vitest"

const source = readFileSync("src-tauri/src/browser-swipe.js", "utf8")

type Answer = (back: boolean, since: number) => string

let clock = 1_000

function scrolls(box: Element, left: number, wide = 500, seen = 200) {
  Object.defineProperties(box, {
    scrollWidth: { configurable: true, value: wide },
    clientWidth: { configurable: true, value: seen },
    scrollLeft: { configurable: true, value: left },
  })
}

function pageWith(html: string) {
  document.documentElement.removeAttribute("style")
  document.body.removeAttribute("style")
  document.body.innerHTML = html
  scrolls(document.documentElement, 0, 200)
  Object.defineProperty(document, "scrollingElement", {
    configurable: true,
    value: document.documentElement,
  })
  const listeners: ((event: unknown) => void)[] = []
  const world: { nessaSwipe?: Answer } = {}
  new Function("window", "performance", "globalThis", source)(
    {
      addEventListener: (_: string, run: (event: unknown) => void) => listeners.push(run),
    },
    { now: () => clock },
    world,
  )
  return {
    wheel(selector: string, event: Record<string, unknown> = {}) {
      const path: Element[] = []
      for (let at = document.querySelector(selector); at; at = at.parentElement)
        path.push(at)
      const heard = {
        isTrusted: true,
        defaultPrevented: false,
        composedPath: () => [...path, document, window],
        ...event,
      }
      for (const run of listeners) run(heard)
      return heard
    },
    answer: (back: boolean, since = 0) => world.nessaSwipe?.(back, since),
  }
}

beforeEach(() => {
  clock = 1_000
})

it("[PAGESWIPE-002|test] a page with nowhere to scroll gives the swipe up", () => {
  const page = pageWith("<main><p>words</p></main>")
  page.wheel("p")
  expect([page.answer(true), page.answer(false)]).toEqual(["free", "free"])
})

it("[PAGESWIPE-002|test] a box under the pointer keeps it only while it has room that way", () => {
  const page = pageWith('<div style="overflow-x: auto"><p>row</p></div>')
  const box = document.querySelector("div") as Element
  page.wheel("p")
  for (const [left, back, forward] of [
    [0, "free", "taken"],
    [150, "taken", "taken"],
    [300, "taken", "free"],
  ] as const) {
    scrolls(box, left)
    expect([page.answer(true), page.answer(false)]).toEqual([back, forward])
  }
  box.setAttribute("style", "overflow-x: auto; direction: rtl")
  scrolls(box, 0)
  expect([page.answer(true), page.answer(false)]).toEqual(["taken", "free"])
  box.setAttribute("style", "overflow-x: hidden")
  expect([page.answer(true), page.answer(false)]).toEqual(["free", "free"])
})

it("[PAGESWIPE-002|test] a document wider than the window keeps it until its edge", () => {
  const page = pageWith("<p>wide</p>")
  scrolls(document.documentElement, 100)
  page.wheel("p")
  expect([page.answer(true), page.answer(false)]).toEqual(["taken", "taken"])
  scrolls(document.documentElement, 0)
  expect(page.answer(true)).toBe("free")
  document.body.setAttribute("style", "overflow-x: hidden")
  expect(page.answer(false)).toBe("free")
})

it("[PAGESWIPE-002|test] a body that scrolls by itself keeps it until its edge", () => {
  const page = pageWith("<p>wide</p>")
  document.documentElement.setAttribute("style", "overflow-x: hidden")
  document.body.setAttribute("style", "overflow-x: auto")
  scrolls(document.body, 100)
  page.wheel("p")
  expect([page.answer(true), page.answer(false)]).toEqual(["taken", "taken"])
  scrolls(document.body, 0)
  expect([page.answer(true), page.answer(false)]).toEqual(["free", "taken"])
  scrolls(document.body, 0, 200)
  document.documentElement.setAttribute("style", "overflow-x: auto")
  document.body.setAttribute("style", "overflow-x: hidden")
  scrolls(document.documentElement, 100)
  expect(page.answer(true)).toBe("taken")
})

it("[PAGESWIPE-002|test] a page that handled the movement, or stops overscroll, keeps it", () => {
  const page = pageWith("<p>map</p>")
  const event = page.wheel("p")
  event.defaultPrevented = true
  expect(page.answer(true)).toBe("taken")
  const sheet = pageWith("<p>sheet</p>")
  sheet.wheel("p")
  const styles = window.getComputedStyle
  window.getComputedStyle = ((each: Element) =>
    Object.assign(styles(each), {
      overscrollBehaviorX: each === document.documentElement ? "none" : "auto",
    })) as typeof styles
  expect(sheet.answer(true)).toBe("taken")
  window.getComputedStyle = styles
})

it("[PAGESWIPE-002|test] says it has not heard a gesture it has not", () => {
  const page = pageWith("<p>words</p>")
  expect(page.answer(true, 10_000)).toBe("unheard")
  page.wheel("p", { isTrusted: false })
  expect(page.answer(true, 10_000)).toBe("unheard")
  page.wheel("p")
  clock += 100
  expect(page.answer(true, 20)).toBe("unheard")
  expect(page.answer(true, 90)).toBe("free")
})
