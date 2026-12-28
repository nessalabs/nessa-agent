// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import capability from "../../../src-tauri/capabilities/desktop.json"
import { followTitlebar, framePressed } from "./titlebar"

const acts: string[] = []
let stop: () => void

beforeEach(() => {
  acts.length = 0
  document.body.innerHTML = ""
  stop = followTitlebar(document, {
    move: async () => void acts.push("move"),
    zoom: async () => void acts.push("zoom"),
  })
  const row = document.querySelector("[data-titlebar-row]") as HTMLElement
  vi.spyOn(row, "getBoundingClientRect").mockReturnValue({ bottom: 48 } as DOMRect)
})

afterEach(() => stop())

const on = (html: string) => {
  const host = document.createElement("div")
  host.innerHTML = html
  document.body.append(host)
  return host.querySelector("[data-under]") as HTMLElement
}
const mouse = (target: Element, type: string, init: MouseEventInit) => {
  const event = new MouseEvent(type, {
    bubbles: true,
    cancelable: true,
    composed: true,
    buttons: type === "mouseup" ? 0 : 1,
    clientX: 100,
    clientY: 20,
    detail: 1,
    ...init,
  })
  target.dispatchEvent(event)
  return event
}
const drag = (target: Element, clientY = 20, button = 0) => {
  const press = mouse(target, "mousedown", { clientY, button })
  mouse(target, "mousemove", { clientY, clientX: 110 })
  mouse(target, "mouseup", { clientY, clientX: 110 })
  return press
}
const double = (target: Element, clientY = 20) => {
  for (const detail of [1, 2]) {
    mouse(target, "mousedown", { detail, clientY })
    mouse(target, "mouseup", { detail, clientY })
  }
}

it("[TITLEBAR-001|unit|free-row-moves-and-zooms] takes a press anywhere in the row, whatever unmarked page is under it", () => {
  const title = on("<main><h1><span data-under>Title</span></h1></main>")
  title.addEventListener("mousedown", (event) => event.stopPropagation())
  expect(drag(title).defaultPrevented).toBe(true)
  double(title)
  expect(acts).toEqual(["move", "zoom"])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] leaves what is below the row, and the other buttons, alone", () => {
  const text = on("<p data-under>Text</p>")
  expect(drag(text, 48).defaultPrevented).toBe(false)
  double(text, 48)
  drag(text, 20, 2)
  expect(acts).toEqual([])
})

it.each([
  "<button><svg data-under></svg></button>",
  '<a href="/"><b data-under>Link</b></a>',
  "<input data-under>",
  '<div role="tab"><span data-under>Tab</span></div>',
  '<div role="separator" data-under></div>',
  '<div tabindex="0"><span data-under>Row</span></div>',
  '<div contenteditable="true"><p data-under>Words</p></div>',
  "<div data-radix-popper-content-wrapper><p data-under>Menu</p></div>",
])("[TITLEBAR-002|unit|controls-keep-their-press] leaves the press to %s", (html) => {
  const under = on(html)
  expect(drag(under).defaultPrevented).toBe(false)
  double(under)
  expect(acts).toEqual([])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] finds a control inside a shadow root", () => {
  const holder = on("<div data-under></div>")
  const button = document.createElement("button")
  holder.attachShadow({ mode: "open" }).append(button)
  drag(button)
  expect(acts).toEqual([])
})

it("[TITLEBAR-002|unit|controls-keep-their-press] carries a pane by its header, and zooms from it", () => {
  const name = on('<header data-drag-pane="1"><b data-under>Chat</b></header>')
  expect(drag(name).defaultPrevented).toBe(false)
  expect(acts).toEqual([])
  double(name)
  expect(acts).toEqual(["zoom"])
})

it("[TITLEBAR-003|unit|plugin-page-moves-and-zooms] takes a page's press only where the page is in the row", () => {
  const frame = on("<iframe data-under></iframe>") as HTMLIFrameElement
  const top = vi.spyOn(frame, "getBoundingClientRect")
  top.mockReturnValue({ top: 0 } as DOMRect)
  const drag = (y: number, on: { control?: boolean; scrollEnds?: number[] } = {}) => {
    framePressed(frame, {
      type: "press",
      at: { x: 9, y },
      clicks: 1,
      control: false,
      scrollEnds: [],
      ...on,
    })
    return framePressed(frame, { type: "move", at: { x: 19, y }, held: true })
  }
  expect(drag(20)).toBe(true)
  expect(drag(48)).toBe(false)
  expect(drag(20, { control: true })).toBe(false)
  expect(drag(20, { scrollEnds: [20] })).toBe(false)
  top.mockReturnValue({ top: 48 } as DOMRect)
  expect(drag(0)).toBe(false)
  expect(acts).toEqual(["move"])
})

it("[TITLEBAR-001|unit|free-row-moves-and-zooms] is allowed what it asks the host for", () => {
  expect(capability.permissions).toEqual(
    expect.arrayContaining([
      "core:window:allow-start-dragging",
      "core:window:allow-internal-toggle-maximize",
    ]),
  )
})

it("[TITLEBAR-002|unit|controls-keep-their-press] leaves a scrollbar at the end of a page that scrolls, drawn over it or beside it", () => {
  const text = on(
    '<div class="page" style="overflow-y:auto"><p data-under>Text</p></div>',
  )
  const page = document.querySelector(".page") as HTMLElement
  vi.spyOn(page, "getBoundingClientRect").mockReturnValue({ right: 104 } as DOMRect)
  vi.spyOn(page, "scrollHeight", "get").mockReturnValue(900)
  vi.spyOn(page, "clientHeight", "get").mockReturnValue(300)
  drag(text)
  expect(acts).toEqual([])
  vi.spyOn(page, "scrollHeight", "get").mockReturnValue(300)
  drag(text)
  expect(acts).toEqual(["move"])
})
