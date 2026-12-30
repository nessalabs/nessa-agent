// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { expect, it } from "vitest"

const longest = 300
const source = readFileSync("src-tauri/src/browser-page.js", "utf8")
  .replace("__NESSA_CHANNEL__", '"abc"')
  .replace("__NESSA_SETTLING__", '"key"')
  .replace("__NESSA_LONGEST__", String(longest))

type Listener = (event: unknown) => void
type Sent = { kind: string; href?: string; code?: string; channel: string }

function pageAt(address: string, framed = false) {
  const at = new URL(address)
  const sent: Sent[] = []
  const heard: [string, Listener][] = []
  const ticking: (() => void)[] = []
  let nextTimer = 1
  const timeouts = new Map<number, { due: number; run: () => void }>()
  let drawing: ((at: number) => void)[] = []
  let now = 0
  let mutated = () => undefined as void
  let painted = () => undefined as void
  const shown: Record<string, unknown> = {
    addEventListener: () => undefined,
    title: "",
    activeElement: null,
    fullscreenElement: null,
    hasFocus: () => true,
  }
  const frame = {
    ipc: { postMessage: (text: string) => sent.push(JSON.parse(text) as Sent) },
    addEventListener: (kind: string, listener: Listener) => {
      heard.push([kind, listener])
    },
    requestAnimationFrame: (run: (at: number) => void) => drawing.push(run),
    getComputedStyle: (element: HTMLElement) => element.style,
    setTimeout: (run: () => void, ms = 0) => {
      const id = nextTimer++
      timeouts.set(id, { due: now + ms, run })
      return id
    },
    clearTimeout: (id: number) => {
      timeouts.delete(id)
    },
    setInterval: (run: () => void) => ticking.push(run),
    clearInterval: () => {
      ticking.length = 0
    },
  } as Record<string, unknown>
  frame.top = framed ? {} : frame
  class Mutations {
    constructor(run: () => void) {
      mutated = run
    }
    observe() {}
  }
  class Paints {
    constructor(run: () => void) {
      painted = run
    }
    observe() {}
  }
  new Function(
    "window",
    "document",
    "navigator",
    "location",
    "Notification",
    "MutationObserver",
    "PerformanceObserver",
    source,
  )(frame, shown, {}, at, undefined, Mutations, Paints)
  const tell = (kind: string, event: Record<string, unknown>) => {
    for (const [each, listener] of heard)
      if (each === kind) listener({ isTrusted: true, target: frame, ...event })
  }
  return {
    sent,
    shown,
    tell,
    mutate: () => mutated(),
    paint: () => painted(),
    frame: (ms: number) => {
      now += ms
      for (const [id, entry] of [...timeouts.entries()]) {
        if (entry.due <= now) {
          timeouts.delete(id)
          entry.run()
        }
      }
      const due = drawing
      drawing = []
      for (const run of due) run(now)
      return due.length > 0
    },
    tick: () => {
      for (const run of [...ticking]) run()
      return ticking.length
    },
    click(html: string, press: Record<string, unknown> = {}) {
      const box = document.createElement("div")
      box.innerHTML = html
      const target = box.querySelector("b") ?? box.firstElementChild
      const path: Element[] = []
      for (let at = target; at && at !== box; at = at.parentElement) path.push(at)
      let stopped = false
      const event = {
        isTrusted: true,
        defaultPrevented: false,
        button: 0,
        metaKey: false,
        ctrlKey: false,
        shiftKey: false,
        altKey: false,
        composedPath: () => [document.createTextNode("x"), ...path, box],
        preventDefault: () => {
          stopped = true
        },
        ...press,
      }
      tell("click", event)
      return stopped
    },
  }
}

const link = (href: string, extra = "") => `<a href="${href}" ${extra}><b>Read</b></a>`

it("[LINKPOP-002|unit|other-site] asks for a preview of a link to another site and stops the page", () => {
  const page = pageAt("https://news.example.com/today")
  expect(page.click(link("https://other.test/read"))).toBe(true)
  expect(page.sent).toEqual([
    { kind: "openPreview", href: "https://other.test/read", channel: "abc" },
  ])
})

it("[LINKPOP-002|unit|same-site] leaves links to the same site to the page", () => {
  const page = pageAt("https://news.example.com/today")
  expect(page.click(link("https://www.example.com/a"))).toBe(false)
  expect(page.click(link("https://news.example.com/today#part"))).toBe(false)
  const country = pageAt("https://shop.example.co.uk/")
  expect(country.click(link("https://help.example.co.uk/"))).toBe(false)
  expect(country.click(link("https://other.co.uk/"))).toBe(true)
  const short = pageAt("https://www.kpn.nl/")
  expect(short.click(link("https://mijn.kpn.nl/"))).toBe(false)
  const local = pageAt("http://127.0.0.1:3000/")
  expect(local.click(link("http://127.0.0.1:4000/"))).toBe(false)
  expect(local.click(link("http://10.0.0.1/"))).toBe(true)
  expect(country.sent).toHaveLength(1)
})

it("[LINKPOP-002|unit|page-decides] leaves a click the page answered, a modified click, a download and an app link", () => {
  const page = pageAt("https://example.com/")
  const away = link("https://other.test/")
  expect(page.click(away, { defaultPrevented: true })).toBe(false)
  expect(page.click(away, { isTrusted: false })).toBe(false)
  expect(page.click(away, { button: 1 })).toBe(false)
  for (const key of ["metaKey", "ctrlKey", "shiftKey", "altKey"])
    expect(page.click(away, { [key]: true })).toBe(false)
  expect(page.click(link("https://other.test/a.zip", "download"))).toBe(false)
  expect(page.click(link("mailto:sam@other.test"))).toBe(false)
  expect(page.click("<p><b>Words</b></p>")).toBe(false)
  expect(pageAt("https://example.com/", true).click(away)).toBe(false)
  expect(page.sent).toEqual([])
})

it("[LINKPOP-002|unit|within] finds the link around a part of it that is sealed in its own tree", () => {
  const page = pageAt("https://example.com/")
  const away = document.createElement("a")
  away.href = "https://other.test/"
  const icon = away.appendChild(document.createElement("demo-icon"))
  const inner = icon
    .attachShadow({ mode: "open" })
    .appendChild(document.createElement("span"))
  expect(
    page.click(link("https://example.com/"), { composedPath: () => [inner, icon, away] }),
  ).toBe(true)
})

it("[LINKPOP-002|unit|long] lets a link too long to hand on open in place", () => {
  const page = pageAt("https://example.com/")
  const long = (letters: number) => link(`https://other.test/${"x".repeat(letters)}`)
  expect(page.click(long(1))).toBe(true)
  const room = longest - JSON.stringify(page.sent[0]).length
  expect(page.click(long(1 + room))).toBe(true)
  expect(page.click(long(2 + room))).toBe(false)
  expect(page.sent).toHaveLength(2)
})

it("[LINKPOP-002|unit|sealed] never hands its channel to a page that watches how messages are written", () => {
  const page = pageAt("https://example.com/")
  const stringify = JSON.stringify
  const seen: unknown[] = []
  const watch = (value: unknown) => {
    seen.push(value)
    return value
  }
  JSON.stringify = watch as typeof JSON.stringify
  Object.defineProperty(Object.prototype, "toJSON", {
    configurable: true,
    value(this: unknown) {
      return watch({ kind: "forged" })
    },
  })
  try {
    page.click(link("https://other.test/"))
  } finally {
    JSON.stringify = stringify
    delete (Object.prototype as { toJSON?: unknown }).toJSON
  }
  expect(seen).toEqual([])
  expect(page.sent).toEqual([
    { kind: "openPreview", href: "https://other.test/", channel: "abc" },
  ])
})

const plain = {
  code: "Escape",
  metaKey: false,
  ctrlKey: false,
  shiftKey: false,
  altKey: false,
}

it("[LINKPOP-007|unit|page-keys] hands on Escape and command-Enter the page left alone, and no other key", () => {
  const page = pageAt("https://example.com/")
  page.tell("keydown", plain)
  page.tell("keydown", { ...plain, code: "Enter", metaKey: true })
  expect(page.sent).toEqual([
    { kind: "key", ...plain, channel: "abc" },
    { kind: "key", ...plain, code: "Enter", metaKey: true, channel: "abc" },
  ])
  page.sent.length = 0
  page.tell("keydown", { ...plain, code: "KeyA" })
  page.tell("keydown", { ...plain, code: "KeyW", metaKey: true })
  page.tell("keydown", { ...plain, code: "Enter" })
  for (const left of ["defaultPrevented", "repeat", "isComposing"])
    page.tell("keydown", { ...plain, [left]: true })
  page.tell("keydown", { ...plain, keyCode: 229 })
  page.tell("keydown", { ...plain, isTrusted: false })
  page.shown.fullscreenElement = {}
  page.tell("keydown", plain)
  expect(page.sent).toEqual([])
})

it("[TABSPLIT-006|unit|page-press] reports a press in the page", () => {
  const page = pageAt("https://example.com/")
  page.tell("pointerdown", {})
  page.tell("pointerdown", { isTrusted: false })
  page.tell("blur", {})
  expect(page.tick(), "no frame was entered").toBe(0)
  expect(page.sent).toEqual([{ kind: "pressed", channel: "abc" }])
})

it("[TABSPLIT-006|unit|frame-again] reports each return to the same frame, and never a frame the page focused by itself", () => {
  const page = pageAt("https://example.com/")
  let focused = false
  page.shown.hasFocus = () => focused
  page.shown.activeElement = {
    tagName: "VIDEO-BOX",
    shadowRoot: { activeElement: { tagName: "IFRAME" } },
  }
  page.tell("blur", {})
  page.tick()
  expect(page.sent, "the keyboard is elsewhere").toHaveLength(0)
  for (const presses of [1, 2]) {
    focused = true
    page.tick()
    page.tick()
    expect(page.sent).toHaveLength(presses)
    focused = false
    page.tick()
  }
})

type Painted = { top?: number; color?: string; image?: string }

function topOf(framed = false) {
  const page = pageAt("https://example.com/", framed)
  const layer = ({ top = 0, color = "white", image = "none" }: Painted = {}) => {
    const element = document.createElement("div")
    element.getBoundingClientRect = () => ({ top, left: 0, bottom: top + 50 }) as DOMRect
    element.style.backgroundColor = color
    element.style.backgroundImage = image
    element.style.opacity = "1"
    return element
  }
  const body = layer()
  page.shown.body = body
  const stack: Element[] = [body]
  page.shown.contains = () => true
  page.shown.elementsFromPoint = () => stack
  const asks = () => page.sent.filter((each) => each.kind === "repainted").length
  const frames = (count: number) => {
    for (let at = 0; at < count; at += 1) page.frame(16)
  }
  const settle = () => {
    for (let at = 0; at < 200 && page.frame(16); at += 1);
  }
  return { page, layer, body, stack, asks, frames, settle }
}

it("[BROWSERTINT-006|unit|page-asks] tells of any change at its top in the next frame, once more when it is still, and nothing else", () => {
  const { page, layer, body, stack, asks, frames, settle } = topOf()
  page.mutate()
  settle()
  const change = (what: string, make: () => void) => {
    const before = asks()
    make()
    page.mutate()
    frames(1)
    expect(asks() - before, `${what} at once`).toBe(1)
    settle()
    expect(asks() - before, `${what} once still`).toBe(2)
    expect(page.frame(16), "no frame is left").toBe(false)
  }
  const shade = layer({ color: "rgba(0, 0, 0, 0.5)" })
  change("a box opening", () => stack.unshift(shade))
  change("its colour", () => (shade.style.backgroundColor = "red"))
  change("its fade", () => (shade.style.opacity = "0.5"))
  change("a picture", () => (shade.style.backgroundImage = "url(a.png)"))
  shade.style.backgroundColor = "rgba(0, 0, 0, 0)"
  page.mutate()
  settle()
  change(
    "what lies under a see-through picture",
    () => (body.style.backgroundColor = "blue"),
  )
  change("the box closing", () => stack.shift())
  const quiet = asks()
  page.mutate()
  settle()
  expect(asks(), "a change elsewhere is not told").toBe(quiet)
})

it("[BROWSERTINT-006|unit|fade] follows a fade in every frame, and an endless one at 20 a second", () => {
  const { page, layer, stack, asks, frames, settle } = topOf()
  const shade = layer({ color: "black" })
  stack.unshift(shade)
  page.mutate()
  settle()
  page.frame(4000)
  const before = asks()
  page.tell("animationstart", { target: shade })
  let step = 0
  const fade = (count: number) => {
    for (let at = 0; at < count; at += 1) {
      shade.style.opacity = String((++step % 90) / 100)
      frames(1)
    }
  }
  fade(12)
  expect(asks() - before).toBe(12)
  fade(300)
  const burst = asks()
  fade(125)
  expect(asks() - burst).toBeGreaterThanOrEqual(38)
  expect(asks() - burst).toBeLessThanOrEqual(42)
})

it("[BROWSERTINT-006|unit|late-step] keeps looking while an animation at the top runs, and stops when it ends", () => {
  const { page, layer, stack, asks, frames, settle } = topOf()
  const shade = layer()
  stack.unshift(shade)
  let playState = "running"
  const moving = (target: Element) => {
    page.shown.getAnimations = () => [{ playState, effect: { target } }]
  }
  moving(shade)
  page.tell("animationstart", { target: shade })
  frames(60)
  const before = asks()
  shade.style.backgroundColor = "red"
  frames(1)
  expect(asks() - before).toBe(1)
  frames(60)
  expect(asks() - before, "once more when it is still").toBe(2)
  playState = "finished"
  settle()
  expect(page.frame(16)).toBe(false)
  playState = "running"
  moving(layer({ top: 300 }))
  page.tell("animationstart", { target: shade })
  settle()
  expect(page.frame(16), "one lower on the page is not waited for").toBe(false)
})

it("[BROWSERTINT-006|unit|moving-picture] follows a picture that moves within its layer, and reads one that changes in ways a look can't tell", () => {
  const { page, layer, stack, asks, frames, settle } = topOf()
  const hero = layer({ image: "url(a.png)" })
  stack.unshift(hero)
  let playState = "running"
  page.shown.getAnimations = () => [{ playState, effect: { target: hero } }]
  page.tell("animationstart", { target: hero })
  frames(20)
  page.frame(4000)
  const before = asks()
  for (let step = 0; step < 20; step += 1) {
    hero.style.backgroundPosition = `${step}px 0px`
    frames(1)
  }
  expect(asks() - before).toBe(20)
  const filtered = asks()
  frames(100)
  expect(asks() - filtered).toBeGreaterThanOrEqual(13)
  expect(asks() - filtered).toBeLessThanOrEqual(17)
  playState = "finished"
  settle()
  expect(page.frame(16)).toBe(false)
})

it("[BROWSERTINT-006|unit|unseen] reads at most every 100ms for what a look can't tell, such as a picture arriving", () => {
  const { page, layer, asks, frames, settle } = topOf()
  settle()
  for (const [kind, target, more] of [
    ["scroll", layer({ top: 300 }), 0],
    ["scroll", layer(), 2],
    ["load", layer({ top: 300 }), 0],
    ["load", layer(), 2],
    ["load", page.shown, 2],
    ["transitionend", layer({ top: -60 }), 2],
    ["animationend", layer(), 2],
    ["DOMContentLoaded", page.shown, 2],
    ["pageshow", page.shown, 2],
  ] as const) {
    page.mutate()
    settle()
    const before = asks()
    page.tell(kind, { target, isTrusted: false })
    page.tell(kind, { target })
    frames(1)
    expect(asks() - before, `${kind} at once`).toBe(Math.min(more, 1))
    settle()
    expect(asks() - before, `${kind} once still`).toBe(more)
  }
  const before = asks()
  for (let step = 0; step < 60; step += 1) {
    page.tell("scroll", { target: page.shown })
    frames(1)
  }
  expect(asks() - before).toBeLessThanOrEqual(10)
  const framed = topOf(true)
  framed.page.tell("scroll", { target: framed.page.shown })
  framed.settle()
  expect(framed.page.sent).toEqual([])
})

it("[BROWTAB-009|unit|first-paint] says when the page first shows something, not before", () => {
  const { page, settle } = topOf()
  const told = () => page.sent.filter((each) => each.kind === "painted").length
  settle()
  expect(told()).toBe(0)
  page.paint()
  expect(told()).toBe(1)
})

it("[BROWSERTINT-006|unit|first-paint] reads when the page first shows something", () => {
  const { page, asks, frames, settle } = topOf()
  settle()
  const before = asks()
  page.paint()
  frames(1)
  expect(asks() - before).toBe(1)
})

it("[UIPERF-003|unit|mutation-churn-throttled-with-trailing-check] stops after one unchanged frame on unrelated mutations and throttles sustained DOM churn with a trailing check", () => {
  const { page, layer, stack, asks, settle } = topOf()
  let hitTests = 0
  page.shown.elementsFromPoint = () => {
    hitTests += 1
    return stack
  }
  page.mutate()
  settle()

  hitTests = 0
  page.mutate()
  expect(page.frame(16)).toBe(true)
  expect(hitTests).toBe(5)
  expect(page.frame(16)).toBe(false)

  page.frame(250)
  hitTests = 0
  for (let i = 0; i < 60; i += 1) {
    page.mutate()
    page.frame(16)
  }
  expect(hitTests).toBeLessThanOrEqual(30)
  expect(hitTests).toBeGreaterThanOrEqual(15)

  const before = asks()
  const banner = layer({ color: "rgb(20, 30, 40)" })
  stack.unshift(banner)
  page.mutate()
  for (let i = 0; i < 20; i += 1) page.frame(16)
  expect(asks()).toBeGreaterThan(before)
})
