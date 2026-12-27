// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { EdgeMove, SplitPanesSource } from "../application/ports"
import { focusPane, singlePane, splitPane, type PaneLayout } from "../model/pane-layout"
import { resizeEdge, type PaneRoom } from "../model/pane-sizing"
import { gridOf, marks } from "../adapters/dom/marks"
import { SplitPanes, type ShownPane } from "./split-panes"

let host: HTMLDivElement
let root: Root
const observed: { target: Element; resized: () => void }[] = []

function steppedFrames() {
  const queued = new Map<number, FrameRequestCallback>()
  let next = 1
  const request = window.requestAnimationFrame
  const cancel = window.cancelAnimationFrame
  window.requestAnimationFrame = (callback) => {
    const id = next++
    queued.set(id, callback)
    return id
  }
  window.cancelAnimationFrame = (id) => {
    queued.delete(id)
  }
  return {
    async run() {
      const pending = [...queued.keys()]
      await act(async () => {
        for (const id of pending) {
          const callback = queued.get(id)
          if (callback === undefined) continue
          queued.delete(id)
          callback(0)
        }
      })
    },
    restore() {
      queued.clear()
      window.requestAnimationFrame = request
      window.cancelAnimationFrame = cancel
    },
  }
}

let frames: ReturnType<typeof steppedFrames>

beforeEach(() => {
  frames = steppedFrames()
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  observed.length = 0
  globalThis.ResizeObserver = class {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe(target: Element) {
      observed.push({ target, resized: () => this.callback([], this) })
    }
    unobserve() {}
    disconnect() {
      observed.length = 0
    }
  }
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  frames.restore()
  host.remove()
})

function fakeSource(
  start: PaneLayout | null,
  { room = { width: 1100, height: 800, spare: 0 } }: { room?: PaneRoom | null } = {},
) {
  let layout = start
  let withheld = false
  const listeners = new Set<() => void>()
  const asked = { resized: [] as EdgeMove[], equalized: 0, fitted: 0 }
  const source: SplitPanesSource = {
    layout: () => (withheld ? null : layout),
    subscribe: (onChange) => {
      listeners.add(onChange)
      return () => listeners.delete(onChange)
    },
    watched: () => [],
    holds: () => true,
    targetable: () => true,
    measure: () => room ?? undefined,
    commitDrop: () => {},
    resize: (move) => asked.resized.push(move),
    equalize: () => asked.equalized++,
    fit: () => asked.fitted++,
  }
  return {
    source,
    asked,
    withhold: () => {
      withheld = true
    },
    change: async (next: PaneLayout | null) => {
      layout = next
      await act(async () => listeners.forEach((listener) => listener()))
    },
    replace: (next: PaneLayout | null) => {
      layout = next
      for (const listener of listeners) listener()
    },
  }
}

const renders: number[] = []
const renderPane = ({ placement, frame, multi }: ShownPane) => {
  renders.push(placement.key)
  return (
    <article className="host-pane" {...frame} data-multi-host={multi || undefined}>
      <header>{placement.key}</header>
    </article>
  )
}

const two = () => splitPane(singlePane("a"), 1, "right", "b")

async function mounted(fake: ReturnType<typeof fakeSource>) {
  renders.length = 0
  await act(async () =>
    root.render(
      <StrictMode>
        <SplitPanes
          source={fake.source}
          renderPane={renderPane}
          empty={<p className="host-empty">Nothing open</p>}
        />
      </StrictMode>,
    ),
  )
}

const grid = () => {
  const found = gridOf(host)
  if (!found) throw new Error("no grid")
  return found
}

const nextPaint = async () => {
  await frames.run()
  await frames.run()
  await frames.run()
}

it("puts the frame on the host's own pane root, with nothing around it", async () => {
  await mounted(fakeSource(two()))
  const panes = [...grid().children].filter((child) => child.matches(".host-pane"))
  expect(panes).toHaveLength(2)
  const [first] = panes as HTMLElement[]
  expect(first.parentElement).toBe(grid())
  expect(first.dataset.paneKey).toBe("1")
  expect(first.dataset.flip).toBe("pane")
  expect(first.dataset.flipId).toBe("1")
  expect(first.hasAttribute(marks.corner)).toBe(true)
  expect(first.style.getPropertyValue("--cw")).toBe("0.5")
  expect(first.hasAttribute("data-multi-host")).toBe(true)
  expect(grid().hasAttribute(marks.multi)).toBe(true)
  expect(host.querySelector(".host-empty")).toBeNull()
})

it("shows the host's empty state while there are no panes", async () => {
  await mounted(fakeSource(null))
  expect(grid().querySelector(".host-empty")?.textContent).toBe("Nothing open")
  expect(grid().hasAttribute(marks.multi)).toBe(false)
})

it("paints a new arrangement on the frame after it commits", async () => {
  host.setAttribute("data-workspace", "")
  const layout = two()
  const fake = fakeSource(layout)
  await mounted(fake)
  await fake.change(splitPane(layout, 2, "bottom", "c"))
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
  await frames.run()
  expect(host.hasAttribute("data-spare-held")).toBe(true)
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(true)
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(3)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
})

it("replaces a draw the source left before that draw commits", async () => {
  host.setAttribute("data-workspace", "")
  const layout = two()
  const fake = fakeSource(layout)
  await mounted(fake)
  const stacked = splitPane(layout, 2, "bottom", "c")
  await fake.change(stacked)
  await frames.run()
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(true)
  requestAnimationFrame(() => fake.replace(layout))
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
  await fake.change(stacked)
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  await nextPaint()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(3)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
})

it("does not paint a draw a later callback in that frame replaced", async () => {
  host.setAttribute("data-workspace", "")
  const layout = two()
  const fake = fakeSource(layout)
  await mounted(fake)
  await fake.change(splitPane(layout, 2, "bottom", "c"))
  await frames.run()
  await frames.run()
  const beside = splitPane(layout, 1, "left", "d")
  requestAnimationFrame(() => fake.replace(beside))
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(true)
  await frames.run()
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  await frames.run()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(3)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
})

it("paints a replaced source's layout though that source never notifies", async () => {
  await mounted(fakeSource(two()))
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  const next = fakeSource(splitPane(two(), 2, "bottom", "c"))
  await act(async () => {
    root.render(
      <StrictMode>
        <SplitPanes
          source={next.source}
          renderPane={renderPane}
          empty={<p className="host-empty">Nothing open</p>}
        />
      </StrictMode>,
    )
  })
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  await nextPaint()
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(3)
})

it("renders again when the arrangement changes, and not when only focus moves", async () => {
  const layout = two()
  const fake = fakeSource(layout)
  await mounted(fake)
  renders.length = 0
  await fake.change(focusPane(layout, 2))
  expect(renders).toEqual([])
  await fake.change(splitPane(layout, 2, "bottom", "c"))
  expect(renders.every((key) => key < 3)).toBe(true)
  expect(host.querySelectorAll(".host-pane")).toHaveLength(2)
  await nextPaint()
  expect(renders.some((key) => key !== 1 && key !== 2)).toBe(true)
  expect(host.querySelectorAll(".host-pane")).toHaveLength(3)
})

it("paints a resize of the same panes on the frame it happens", async () => {
  const layout = two()
  const fake = fakeSource(layout)
  await mounted(fake)
  await frames.run()
  const first = () => grid().querySelector<HTMLElement>(".host-pane")
  expect(first()?.style.getPropertyValue("--cw")).toBe("0.5")
  const wider = resizeEdge(layout, { axis: "x", column: 0 }, 0.7, 1000)
  await fake.change(wider)
  expect(first()?.style.getPropertyValue("--cw")).toBe("0.7")
  expect(grid().querySelectorAll(".host-pane")).toHaveLength(2)
  expect(host.hasAttribute("data-spare-held")).toBe(false)
  const narrower = resizeEdge(wider, { axis: "x", column: 0 }, 0.35, 1000)
  await fake.change(narrower)
  expect(first()?.style.getPropertyValue("--cw")).toBe("0.35")
})

it("resizes, evens and fits through the source", async () => {
  const fake = fakeSource(two())
  await mounted(fake)
  const edge = grid().querySelector<HTMLElement>('[role="separator"]')
  if (!edge) throw new Error("no edge")
  expect(edge.getAttribute("aria-label")).toBe("Resize Columns")
  await act(async () =>
    edge.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }),
    ),
  )
  expect(fake.asked.resized).toEqual([
    { edge: { axis: "x", column: 0 }, fraction: (546 + 16) / 1092, pair: 1092 },
  ])
  await act(async () => edge.dispatchEvent(new MouseEvent("dblclick", { bubbles: true })))
  expect(fake.asked.equalized).toBe(1)
  const fitted = fake.asked.fitted
  await act(async () => observed.find((each) => each.target === grid())?.resized())
  await frames.run()
  expect(fake.asked.fitted).toBe(fitted + 1)
})

it("fits outside resize delivery and coalesces notifications before that frame", async () => {
  const fake = fakeSource(two())
  await mounted(fake)
  const resize = observed.find((each) => each.target === grid())?.resized
  if (!resize) throw new Error("grid is not observed")
  await act(async () => {
    resize()
    resize()
  })
  expect(fake.asked.fitted).toBe(0)
  await frames.run()
  expect(fake.asked.fitted).toBe(1)
})

it("retires queued and late fits when the source changes or the grid unmounts", async () => {
  const first = fakeSource(two())
  await mounted(first)
  const retired = observed.find((each) => each.target === grid())?.resized
  if (!retired) throw new Error("grid is not observed")
  const current = fakeSource(two())
  await mounted(current)
  await act(async () => retired())
  await frames.run()
  expect(first.asked.fitted).toBe(0)
  const resize = observed.find((each) => each.target === grid())?.resized
  if (!resize) throw new Error("replacement grid is not observed")
  await act(async () => resize())
  await act(async () => root.unmount())
  root = createRoot(host)
  await act(async () => resize())
  await frames.run()
  expect(current.asked.fitted).toBe(0)
})

it("asks nothing of an edge moved with no room measured, or with the layout gone", async () => {
  const unmeasured = fakeSource(two(), { room: null })
  await mounted(unmeasured)
  const edgeOf = () => {
    const found = grid().querySelector<HTMLElement>('[role="separator"]')
    if (!found) throw new Error("no edge")
    return found
  }
  const nudge = () =>
    act(async () =>
      edgeOf().dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true }),
      ),
    )
  await nudge()
  expect(unmeasured.asked.resized).toEqual([])
  const gone = fakeSource(two())
  await mounted(gone)
  gone.withhold()
  await nudge()
  expect(gone.asked.resized).toEqual([])
  await gone.change(null)
  expect(grid().querySelector('[role="separator"]')).not.toBeNull()
  await nextPaint()
  expect(grid().querySelector('[role="separator"]')).toBeNull()
  expect(grid().querySelector(".host-empty")).not.toBeNull()
})
