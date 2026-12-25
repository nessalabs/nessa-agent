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
  const waiting: (() => void)[] = []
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
    setTimeout: (run: () => void) => waiting.push(run),
    setInterval: (run: () => void) => ticking.push(run),
    clearInterval: () => {
      ticking.length = 0
    },
  } as Record<string, unknown>
  frame.top = framed ? {} : frame
  new Function("window", "document", "navigator", "location", "Notification", source)(
    frame,
    shown,
    {},
    at,
    undefined,
  )
  const tell = (kind: string, event: Record<string, unknown>) => {
    for (const [each, listener] of heard)
      if (each === kind) listener({ isTrusted: true, target: frame, ...event })
  }
  return {
    sent,
    shown,
    tell,
    pass: () => {
      const due = waiting.splice(0)
      for (const run of due) run()
      return due.length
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

it("[BROWSERTINT-006|unit|page-asks] asks for a read when its top may have changed, at once, at most every 100ms, and again once it is still", () => {
  const page = pageAt("https://example.com/")
  page.shown.body = document.createElement("body")
  const box = (top: number) => {
    const element = document.createElement("div")
    element.getBoundingClientRect = () => ({ top }) as DOMRect
    return element
  }
  const asks = () => page.sent.filter((each) => each.kind === "repainted").length
  for (let step = 0; step < 30; step += 1) page.tell("scroll", { target: page.shown })
  expect(asks(), "the first step asks at once").toBe(1)
  expect(page.pass(), "one rest is running").toBe(1)
  expect(asks()).toBe(2)
  page.tell("scroll", { target: page.shown })
  for (let pass = 0; pass < 5; pass += 1) page.pass()
  expect(asks(), "a step taken during a rest is asked for twice more").toBe(4)
  expect(page.pass(), "no timer is left").toBe(0)
  for (const [kind, target, more] of [
    ["scroll", box(300), 0],
    ["scroll", box(0), 2],
    ["transitionend", box(300), 0],
    ["transitionend", box(-60), 2],
    ["transitionend", page.shown.body, 2],
    ["DOMContentLoaded", page.shown, 2],
    ["load", page.shown, 2],
    ["pageshow", page.shown, 2],
  ] as const) {
    const before = asks()
    page.tell(kind, { target, isTrusted: false })
    page.tell(kind, { target })
    expect(asks() - before, `${kind} at once`).toBe(Math.min(more, 1))
    for (let pass = 0; pass < 5; pass += 1) page.pass()
    expect(asks() - before, `${kind} once still`).toBe(more)
  }
  const framed = pageAt("https://example.com/", true)
  framed.tell("scroll", { target: framed.shown })
  expect(framed.sent).toEqual([])
})
