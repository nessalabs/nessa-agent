// @vitest-environment jsdom
import { readFileSync } from "node:fs"
import { beforeEach, expect, it, vi } from "vitest"
import { pickedElementOf } from "./model/page-element"

const source = readFileSync("src-tauri/src/browser-point.js", "utf8")

type Ask = (on: boolean, keep: readonly string[], taken: string | null) => unknown

let at: Element

beforeEach(() => {
  document.body.innerHTML = ""
  document.elementsFromPoint = () => [at]
  document.elementFromPoint = () => at
  HTMLElement.prototype.showPopover = () => {}
  HTMLElement.prototype.hidePopover = () => {}
  vi.stubGlobal("CSS", { escape: (text: string) => text })
})

function page(html: string, selector: string) {
  document.body.innerHTML = html
  const listeners = new Map<string, ((event: unknown) => void)[]>()
  const world: { nessaPoint?: Ask } = {}
  const view: Record<string, unknown> = {
    addEventListener: (kind: string, run: (event: unknown) => void) =>
      listeners.set(kind, [...(listeners.get(kind) ?? []), run]),
    removeEventListener: () => {},
  }
  view.top = view
  new Function(
    "window",
    "globalThis",
    "requestAnimationFrame",
    "cancelAnimationFrame",
    source,
  )(
    view,
    world,
    () => 0,
    () => {},
  )
  const hear = (kind: string, event: object = {}) => {
    for (const run of listeners.get(kind) ?? []) run(event)
  }
  const ask = (keep: readonly string[] = [], taken: string | null = null) =>
    pickedElementOf(world.nessaPoint?.(true, keep, taken))
  ask()
  return {
    ask,
    hear,
    click(chosen = selector, isTrusted = true) {
      const element = document.querySelector(chosen)
      if (!element) throw new Error(`no ${chosen}`)
      at = element
      hear("pointerdown", {
        type: "pointerdown",
        isTrusted,
        button: 0,
        clientX: 1,
        clientY: 1,
        preventDefault() {},
        stopImmediatePropagation() {},
      })
    },
  }
}

const loneHalf = /[\uD800-\uDFFF]/u

it("[PAGEPOINT-002|test|answer-read] a pick is told again until the window says it took it", () => {
  const shop = page("<button>Save</button><i>x</i>", "button")
  shop.click()
  const first = shop.ask()
  expect(first?.name).toBe("Save")
  expect(shop.ask()?.mark).toBe(first?.mark)
  expect(shop.ask([], first?.mark)).toBeNull()
  shop.click("i")
  const second = shop.ask([], first?.mark)
  expect(second?.label).toBe("i")
  expect(shop.ask([second?.mark ?? ""])).toBeNull()
})

it("[PAGEPOINT-002|test|answer-read] a page that is left lets go of picking", () => {
  const shop = page("<button>Save</button>", "button")
  expect(document.querySelector("nessa-point")).not.toBeNull()
  shop.hear("pagehide")
  expect(document.querySelector("nessa-point")).toBeNull()
})

it("[PAGEPOINT-002|test|answer-read] cutting long text never leaves half a character, and stays within what the window reads", () => {
  const shop = page(`<p aria-label="${"😀".repeat(9000)}">a${"😀".repeat(3000)}</p>`, "p")
  shop.click()
  const picked = shop.ask()
  expect(picked?.name).toBe(`${"😀".repeat(79)}…`)
  expect(picked?.html.endsWith("…")).toBe(true)
  expect(JSON.stringify([picked?.name, picked?.html])).not.toMatch(loneHalf)
})

it("[PAGEPOINT-002|test|answer-read] what was typed on the page is not told", () => {
  const shop = page(
    `<section><b>Note</b><textarea>typed one</textarea><div class="editor">typed two</div></section>`,
    "section",
  )
  const editor = document.querySelector(".editor")
  if (editor) Object.defineProperty(editor, "isContentEditable", { value: true })
  shop.click()
  const told = shop.ask()
  expect(told?.name).toBe("Note")
  expect(told?.html).not.toContain("typed")
  shop.ask([], told?.mark)
  shop.click(".editor")
  expect(JSON.stringify(shop.ask([], told?.mark))).not.toContain("typed two")
})

it("[PAGEPOINT-002|test|answer-read] a field's value, a nonce and an inner page are not told", () => {
  const shop = page(
    `<section><input value="typed" nonce="n0nce"><iframe srcdoc="inner"></iframe></section>`,
    "section",
  )
  shop.click()
  const told = shop.ask()
  expect(told?.html).toBe("<section><input><iframe></iframe></section>")
  shop.ask([], told?.mark)
  shop.click("input")
  expect(JSON.stringify(shop.ask([], told?.mark))).not.toContain("typed")
})

it("[PAGEPOINT-002|test|answer-read] a click the page made itself picks nothing", () => {
  const shop = page("<button>Save</button>", "button")
  shop.click("button", false)
  expect(shop.ask()).toBeNull()
})
