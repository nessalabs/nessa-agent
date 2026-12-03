// @vitest-environment jsdom
/**
 * The column's title goes where the laid-out widths say (`titlePlacement`):
 * inline in the titlebar row when it fits there, below it when not — and
 * moves when the room changes, before the frame paints.
 */
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { titleBreathingRoom } from "../model/column-title"
import { ColumnHeader } from "./column-header"

/** A ResizeObserver whose widths the test sets, as the page's layout would. */
const observed = new Set<{ callback: ResizeObserverCallback; targets: Element[] }>()
const widths = new Map<string, number>()
const widthOf = (element: Element) =>
  widths.get(
    element.classList.contains("desktop-column-sizer")
      ? "title"
      : element.classList.contains("desktop-column-action")
        ? "action"
        : "row",
  ) ?? 0

function layOut(next: { row: number; title: number; action: number }) {
  for (const [key, value] of Object.entries(next)) widths.set(key, value)
  for (const { callback, targets } of observed)
    callback(
      targets.map(
        (target) =>
          ({ target, contentRect: { width: widthOf(target) } }) as ResizeObserverEntry,
      ),
      {} as ResizeObserver,
    )
}

const frames = new Map<number, FrameRequestCallback>()
let frameId = 0
const paint = () => {
  const pending = [...frames.values()]
  frames.clear()
  for (const callback of pending) callback(0)
}

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  vi.stubGlobal("requestAnimationFrame", (callback: FrameRequestCallback) => {
    const id = ++frameId
    frames.set(id, callback)
    return id
  })
  vi.stubGlobal("cancelAnimationFrame", (id: number) => frames.delete(id))
  class Observer {
    private entry = {
      callback: (() => {}) as ResizeObserverCallback,
      targets: [] as Element[],
    }
    constructor(callback: ResizeObserverCallback) {
      this.entry.callback = callback
      observed.add(this.entry)
    }
    observe(target: Element) {
      this.entry.targets.push(target)
    }
    unobserve() {}
    disconnect() {
      observed.delete(this.entry)
    }
  }
  Object.assign(globalThis, { ResizeObserver: Observer })
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  widths.clear()
  frames.clear()
  vi.unstubAllGlobals()
})

const title = () =>
  host.querySelector<HTMLElement>(".desktop-column-title:not(.desktop-column-sizer)")

it("sits inline in the titlebar row when it fits, and below it when it does not", () => {
  act(() =>
    root.render(<ColumnHeader title="desktop-app" action={<button type="button" />} />),
  )
  act(() => layOut({ row: 300, title: 110, action: 28 }))
  act(paint)
  expect(title()?.dataset.placement).toBe("inline")
  expect(title()?.parentElement?.classList.contains("desktop-column-bar")).toBe(true)

  // The sidebar folds: the row's content now starts after the window's controls.
  act(() => layOut({ row: 110, title: 110, action: 28 }))
  act(paint)
  expect(title()?.dataset.placement).toBe("below")
  expect(title()?.previousElementSibling?.classList.contains("desktop-column-bar")).toBe(
    true,
  )

  // Room again, with room to breathe.
  act(() => layOut({ row: 110 + 28 + titleBreathingRoom, title: 110, action: 28 }))
  act(paint)
  expect(title()?.dataset.placement).toBe("inline")
})

it("paints the fitting row, not a below row the next frame removes", () => {
  const client = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth")
  Object.defineProperty(HTMLElement.prototype, "clientWidth", {
    configurable: true,
    get() {
      const element = this as HTMLElement
      if (element.classList.contains("desktop-column-sizer")) return 110
      if (element.classList.contains("desktop-column-action")) return 28
      if (element.classList.contains("desktop-column-bar")) return 300
      return 0
    },
  })
  const computed = vi.spyOn(window, "getComputedStyle").mockImplementation(
    () =>
      ({
        getPropertyValue: () => "0px",
      }) as unknown as CSSStyleDeclaration,
  )
  try {
    act(() =>
      root.render(<ColumnHeader title="desktop-app" action={<button type="button" />} />),
    )
    expect(title()?.dataset.placement).toBe("inline")
    expect(title()?.parentElement?.classList.contains("desktop-column-bar")).toBe(true)
    expect(frames.size).toBe(0)
  } finally {
    computed.mockRestore()
    if (client) Object.defineProperty(HTMLElement.prototype, "clientWidth", client)
    else Reflect.deleteProperty(HTMLElement.prototype, "clientWidth")
  }
})

it("treats an empty box as not yet measured, so the first real width does not glide", () => {
  const starts: string[] = []
  HTMLElement.prototype.animate = function (keyframes) {
    const frames = Array.isArray(keyframes) ? keyframes : []
    const transform = frames[0]?.transform
    if (typeof transform === "string") starts.push(transform)
    return { finished: Promise.resolve(), cancel() {} } as unknown as Animation
  }
  const client = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "clientWidth")
  Object.defineProperty(HTMLElement.prototype, "clientWidth", {
    configurable: true,
    get() {
      return 0
    },
  })
  const computed = vi.spyOn(window, "getComputedStyle").mockImplementation(
    () =>
      ({
        getPropertyValue(name: string) {
          if (name === "--desktop-base") return "160ms"
          if (name === "--desktop-column-title-block") return "32px"
          return "0px"
        },
      }) as CSSStyleDeclaration,
  )
  try {
    act(() => root.render(<ColumnHeader title="desktop-app" />))
    expect(title()?.dataset.placement).toBe("below")
    act(() => layOut({ row: 400, title: 110, action: 0 }))
    act(paint)
    expect(title()?.dataset.placement).toBe("inline")
    expect(starts).toEqual([])
  } finally {
    computed.mockRestore()
    Reflect.deleteProperty(HTMLElement.prototype, "animate")
    if (client) Object.defineProperty(HTMLElement.prototype, "clientWidth", client)
    else Reflect.deleteProperty(HTMLElement.prototype, "clientWidth")
  }
})

it("draws one title, whichever row it is in, and a column without one measures nothing", () => {
  act(() => root.render(<ColumnHeader title="Running" />))
  act(() => layOut({ row: 400, title: 80, action: 0 }))
  expect(host.querySelectorAll("h2")).toHaveLength(1)
  act(() => root.render(<ColumnHeader action={<button type="button" />} />))
  expect(host.querySelector(".desktop-column-title")).toBeNull()
  expect(host.querySelector(".desktop-column-bar")?.hasAttribute("data-title")).toBe(
    false,
  )
})

it("starts the glide where the title's row left the body", () => {
  const starts: string[] = []
  HTMLElement.prototype.animate = function (keyframes) {
    const frames = Array.isArray(keyframes) ? keyframes : []
    const transform = frames[0]?.transform
    if (typeof transform === "string" && transform.startsWith("translateY"))
      starts.push(transform)
    return { finished: Promise.resolve(), cancel() {} } as unknown as Animation
  }
  const hadAnimations = "getAnimations" in Element.prototype
  const getAnimations = Element.prototype.getAnimations
  Element.prototype.getAnimations = () => []
  const computed = vi.spyOn(window, "getComputedStyle").mockImplementation((element) => {
    const bar =
      element instanceof HTMLElement && element.classList.contains("desktop-column-bar")
    return {
      getPropertyValue(name: string) {
        if (!bar) return ""
        if (name === "--desktop-base") return "160ms"
        if (name === "--desktop-ease") return "ease"
        if (name === "--desktop-column-title-block") return "32px"
        return ""
      },
    } as CSSStyleDeclaration
  })
  try {
    act(() =>
      root.render(
        <ColumnHeader title="desktop-app">
          <div className="column-body" />
        </ColumnHeader>,
      ),
    )
    // The first placement has nothing to glide from.
    act(() => layOut({ row: 100, title: 110, action: 0 }))
    act(paint)
    expect(title()?.dataset.placement).toBe("below")
    expect(starts).toEqual([])
    // The below row goes away and the body moves up, so the glide starts below.
    act(() => layOut({ row: 400, title: 110, action: 0 }))
    act(paint)
    expect(title()?.dataset.placement).toBe("inline")
    // The below row arrives and the body moves down, so the glide starts above.
    act(() => layOut({ row: 100, title: 110, action: 0 }))
    act(paint)
    expect(title()?.dataset.placement).toBe("below")
    expect(starts).toEqual(["translateY(32px)", "translateY(-32px)"])
  } finally {
    computed.mockRestore()
    Reflect.deleteProperty(HTMLElement.prototype, "animate")
    if (hadAnimations) Element.prototype.getAnimations = getAnimations
    else Reflect.deleteProperty(Element.prototype, "getAnimations")
  }
})

it("measures during observer delivery and commits only the latest widths before the next paint", () => {
  act(() => root.render(<ColumnHeader title="desktop-app" />))
  act(() => layOut({ row: 400, title: 110, action: 0 }))
  expect(title()?.dataset.placement).toBe("below")
  expect(frames.size).toBe(1)
  act(() => layOut({ row: 100, title: 110, action: 0 }))
  expect(frames.size).toBe(1)
  act(paint)
  expect(title()?.dataset.placement).toBe("below")
  act(() => layOut({ row: 400, title: 110, action: 0 }))
  act(paint)
  expect(title()?.dataset.placement).toBe("inline")
  act(() => layOut({ row: 100, title: 110, action: 0 }))
  act(() => root.render(<ColumnHeader />))
  expect(frames.size).toBe(0)
  act(paint)
  expect(host.querySelector("h2")).toBeNull()
})
