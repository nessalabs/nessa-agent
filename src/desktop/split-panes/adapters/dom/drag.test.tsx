// @vitest-environment jsdom
import { act, useRef, useSyncExternalStore, type RefObject } from "react"
import { SplitPanes, type ShownPane } from "../../ui/split-panes"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { Drop, SplitPanesSource } from "../../application/ports"
import { dropOutcome } from "../../model/drop"
import { panesOf, singlePane, splitPane, type PaneLayout } from "../../model/pane-layout"
import type { PaneRoom } from "../../model/pane-sizing"
import { saying, useSplitPanesDrag, type SplitPanesDragOptions } from "./drag"
import { FlipScope } from "./flip"
import { classes, gridOf, marks } from "./marks"

let host: HTMLDivElement
const animated: {
  element: Element
  keyframes: Keyframe[]
  duration: unknown
  cancelled: boolean
}[] = []

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const finished = Promise.resolve()
  animated.length = 0
  Element.prototype.animate = function (this: Element, keyframes, timing) {
    const asked = {
      element: this,
      keyframes: keyframes as Keyframe[],
      duration: typeof timing === "object" ? timing.duration : timing,
      cancelled: false,
    }
    animated.push(asked)
    return {
      cancel() {
        asked.cancelled = true
      },
      finished,
      id: "",
    } as unknown as Animation
  }
  Element.prototype.getAnimations = () => []
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

function fakeSource(
  start: PaneLayout,
  { room = { width: 1100, height: 800, spare: 0 } }: { room?: PaneRoom | null } = {},
) {
  let layout: PaneLayout | null = start
  const listeners = new Set<() => void>()
  const changed = () => listeners.forEach((listener) => listener())
  const state = {
    watched: [] as unknown[],
    items: new Set(["x"]),
    targetable: true,
    measured: 0,
    drops: [] as Drop[],
    subscribed: 0,
  }
  const source: SplitPanesSource = {
    layout: () => layout,
    subscribe: (onChange) => {
      state.subscribed++
      listeners.add(onChange)
      return () => {
        state.subscribed--
        listeners.delete(onChange)
      }
    },
    watched: () => state.watched,
    holds: (item) => state.items.has(item),
    targetable: () => state.targetable,
    measure: () => {
      state.measured++
      return room ?? undefined
    },
    commitDrop: (drop) => {
      state.drops.push(drop)
      const outcome = layout
        ? dropOutcome(layout, drop.carried, drop.target, drop.zone, drop.room)
        : null
      if (outcome) layout = outcome.layout
      changed()
    },
    resize: () => {},
    equalize: () => {},
    fit: () => {},
  }
  return {
    source,
    state,
    change: (next: Partial<{ layout: PaneLayout | null; watched: unknown[] }>) => {
      if (next.layout !== undefined) layout = next.layout
      if (next.watched) state.watched = next.watched
      changed()
    },
    layout: () => layout,
  }
}

type Fake = ReturnType<typeof fakeSource>

function Host({ fake, options }: { fake: Fake; options: SplitPanesDragOptions }) {
  const root = useRef<HTMLDivElement>(null)
  useSplitPanesDrag(root, fake.source, options)
  const layout = fake.layout()
  return <Page root={root} layout={layout} />
}

function FlippingHost({ fake, options }: { fake: Fake; options: SplitPanesDragOptions }) {
  const root = useRef<HTMLDivElement>(null)
  useSplitPanesDrag(root, fake.source, options)
  const layout = useSyncExternalStore(fake.source.subscribe, fake.layout)
  return (
    <FlipScope shape={JSON.stringify(layout?.columns)} root={root}>
      <Page root={root} layout={layout} />
    </FlipScope>
  )
}

function HoldingHost({ fake, options }: { fake: Fake; options: SplitPanesDragOptions }) {
  const root = useRef<HTMLDivElement>(null)
  useSplitPanesDrag(root, fake.source, options)
  return (
    <div ref={root} data-workspace>
      <SplitPanes
        source={fake.source}
        empty={null}
        renderPane={({ placement, frame }: ShownPane) => (
          <article {...frame} aria-label={`Pane ${placement.item}`}>
            <header
              data-split-keeps="top-left"
              data-drag-pane={placement.key}
              data-host-mark
            >
              {placement.item}
            </header>
            <div data-split-through>
              <div data-split-scroll>
                <div>
                  <p>{`${placement.item} words`}</p>
                </div>
              </div>
              <footer data-split-keeps="foot">composer</footer>
            </div>
          </article>
        )}
      />
    </div>
  )
}

function holdFrames() {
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
    run() {
      for (const id of [...queued.keys()]) {
        const callback = queued.get(id)
        if (callback === undefined) continue
        queued.delete(id)
        callback(performance.now())
      }
    },
    restore() {
      queued.clear()
      window.requestAnimationFrame = request
      window.cancelAnimationFrame = cancel
    },
  }
}

function Page({
  root,
  layout,
}: {
  root: RefObject<HTMLDivElement | null>
  layout: PaneLayout | null
}) {
  return (
    <div ref={root}>
      <div className="cover" data-drag-item="x">
        Item x
      </div>
      <div data-split-grid>
        {(layout ? panesOf(layout) : []).map((pane) => (
          <article
            key={pane.key}
            data-pane-key={pane.key}
            aria-label={`Pane ${pane.item}`}
            {...{ [marks.corner]: pane.key === 1 || undefined }}
          >
            <header data-split-keeps="top-left" data-drag-pane={pane.key} data-host-mark>
              {pane.item}
            </header>
            <div data-split-through>
              <div data-split-scroll>
                <div>
                  <p>{`${pane.item} words`}</p>
                </div>
              </div>
              <footer data-split-keeps="foot">composer</footer>
            </div>
          </article>
        ))}
      </div>
    </div>
  )
}

const options = (
  overrides: Partial<SplitPanesDragOptions> = {},
): SplitPanesDragOptions => ({
  copySize: null,
  previewPanes: true,
  copyOf: (carried, { pane, picture }) => {
    if (carried.kind === "pane" && pane) return picture(pane)
    const copy = document.createElement("article")
    copy.textContent = `copy of ${carried.kind === "item" ? carried.item : ""}`
    return copy
  },
  covered: () => [],
  ...overrides,
})

async function mounted(
  fake: Fake,
  opts: SplitPanesDragOptions = options(),
  Drawn: typeof Host = Host,
) {
  const root = createRoot(host)
  await act(async () => root.render(<Drawn fake={fake} options={opts} />))
  layOut()
  return root
}

function layOut() {
  const grid = gridOf(host)
  if (grid) grid.getBoundingClientRect = () => new DOMRect(0, 0, 1100, 800)
  host.querySelectorAll<HTMLElement>("[data-pane-key]").forEach((pane, index) => {
    pane.getBoundingClientRect = () => new DOMRect(index * 554, 0, 546, 800)
  })
}

const two = () => splitPane(singlePane("a"), 1, "right", "b")

const painted = () =>
  act(
    async () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() => setTimeout(() => resolve(), 1)),
      ),
  )
const frames = () =>
  act(
    async () =>
      new Promise<void>((resolve) =>
        requestAnimationFrame(() =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
      ),
  )
const pointer = (type: string, x: number, y: number, target: EventTarget = window) =>
  target.dispatchEvent(
    new PointerEvent(type, {
      clientX: x,
      clientY: y,
      button: 0,
      buttons: type === "pointerup" ? 0 : 1,
      bubbles: true,
      cancelable: true,
    }),
  )
const press = async (x: number, y: number, target: Element) => {
  pointer("pointerdown", x, y, target)
  await painted()
}
const element = (selector: string) => {
  const found = host.querySelector<HTMLElement>(selector)
  if (!found) throw new Error(`no ${selector}`)
  return found
}
const said = () => host.querySelector('[role="status"]')?.textContent
const carrying = () => host.querySelector(`[${marks.carrying}]`) !== null
const liftOntoTwo = async () => {
  await press(60, 16, element('[data-drag-pane="1"]'))
  pointer("pointermove", 90, 40)
  pointer("pointermove", 827, 400)
  await frames()
}
const items = (fake: Fake) => {
  const layout = fake.layout()
  return layout ? panesOf(layout).map((pane) => pane.item) : []
}

it("puts a start WebKit moved on ready back to the instant the pair was given", async () => {
  const held: { startTime: number | null; playState: string }[] = []
  const release: Array<() => void> = []
  Element.prototype.animate = function (this: Element, keyframes, timing) {
    const asked = {
      element: this,
      keyframes: keyframes as Keyframe[],
      duration: typeof timing === "object" ? timing.duration : timing,
      cancelled: false,
    }
    animated.push(asked)
    const animation = {
      cancel() {
        asked.cancelled = true
      },
      finished: Promise.resolve(),
      id: "",
      playState: "running",
      startTime: null as number | null,
      ready: null as Promise<unknown> | null,
    }
    animation.ready = new Promise<void>((resolve) => {
      release.push(() => {
        animation.startTime = 99999
        resolve()
      })
    })
    held.push(animation)
    return animation as unknown as Animation
  }
  Object.defineProperty(document, "timeline", {
    configurable: true,
    value: { currentTime: 1234 },
  })
  try {
    const fake = fakeSource(two())
    const root = await mounted(fake)
    await liftOntoTwo()
    const paired = held.filter((animation) => animation.startTime === 1234)
    expect(paired.length).toBeGreaterThan(1)
    for (const fulfill of release) fulfill()
    expect(paired.every((animation) => animation.startTime === 99999)).toBe(true)
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    expect(paired.every((animation) => animation.startTime === 1234)).toBe(true)
    await act(async () => root.unmount())
  } finally {
    Reflect.deleteProperty(document, "timeline")
  }
})

it("treats a cancelled preview's ready rejection as letting go", async () => {
  const unhandled: unknown[] = []
  const reported: unknown[] = []
  const previous = globalThis.reportError
  globalThis.reportError = (error: unknown) => {
    reported.push(error)
  }
  const onUnhandled = (reason: unknown) => {
    unhandled.push(reason)
  }
  process.on("unhandledRejection", onUnhandled)
  const animations: { startTime: number | null; cancelReady: () => void }[] = []
  Element.prototype.animate = function (this: Element, keyframes, timing) {
    const asked = {
      element: this,
      keyframes: keyframes as Keyframe[],
      duration: typeof timing === "object" ? timing.duration : timing,
      cancelled: false,
    }
    animated.push(asked)
    const animation = {
      cancel() {
        asked.cancelled = true
      },
      finished: Promise.resolve(),
      id: "",
      playState: "pending",
      startTime: null as number | null,
      ready: null as Promise<unknown> | null,
      cancelReady: () => {},
    }
    animation.ready = new Promise<void>((_resolve, reject) => {
      animation.cancelReady = () => {
        animation.playState = "idle"
        reject(new DOMException("cancelled", "AbortError"))
      }
    })
    animations.push(animation)
    return animation as unknown as Animation
  }
  Object.defineProperty(document, "timeline", {
    configurable: true,
    value: { currentTime: 1234 },
  })
  try {
    const root = await mounted(fakeSource(two()))
    await liftOntoTwo()
    const paired = animations.filter((animation) => animation.startTime === 1234)
    expect(paired.length).toBeGreaterThan(0)
    await act(async () => {
      for (const animation of paired) animation.cancelReady()
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    expect(unhandled).toEqual([])
    expect(reported).toEqual([])
    await act(async () => root.unmount())
  } finally {
    process.removeListener("unhandledRejection", onUnhandled)
    if (previous === undefined) Reflect.deleteProperty(globalThis, "reportError")
    else globalThis.reportError = previous
    Reflect.deleteProperty(document, "timeline")
  }
})

it("keeps a ready failure that is not cancellation", async () => {
  const reported: unknown[] = []
  const previous = globalThis.reportError
  globalThis.reportError = (error: unknown) => {
    reported.push(error)
  }
  const animations: { startTime: number | null; failReady: () => void }[] = []
  Element.prototype.animate = function (this: Element, keyframes, timing) {
    const asked = {
      element: this,
      keyframes: keyframes as Keyframe[],
      duration: typeof timing === "object" ? timing.duration : timing,
      cancelled: false,
    }
    animated.push(asked)
    const animation = {
      cancel() {
        asked.cancelled = true
      },
      finished: Promise.resolve(),
      id: "",
      playState: "pending",
      startTime: null as number | null,
      ready: null as Promise<unknown> | null,
      failReady: () => {},
    }
    animation.ready = new Promise<void>((_resolve, reject) => {
      animation.failReady = () => reject(new Error("clock failed"))
    })
    animations.push(animation)
    return animation as unknown as Animation
  }
  Object.defineProperty(document, "timeline", {
    configurable: true,
    value: { currentTime: 1234 },
  })
  try {
    const root = await mounted(fakeSource(two()))
    await liftOntoTwo()
    const paired = animations.filter((animation) => animation.startTime === 1234)
    expect(paired.length).toBeGreaterThan(0)
    await act(async () => {
      paired[0]?.failReady()
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    expect(reported.map((error) => (error as Error).message)).toContain("clock failed")
    await act(async () => root.unmount())
  } finally {
    if (previous === undefined) Reflect.deleteProperty(globalThis, "reportError")
    else globalThis.reportError = previous
    Reflect.deleteProperty(document, "timeline")
  }
})

it("a target-only drop leaves pane bodies available", async () => {
  const fake = fakeSource(two())
  const commit = fake.source.commitDrop
  vi.spyOn(fake.source, "commitDrop").mockImplementation((drop) => {
    expect(host.querySelector("[data-drag-settling]")).toBeNull()
    commit(drop)
  })
  const root = await mounted(
    fake,
    options({ previewPanes: false, copySize: { width: 280, height: 44 } }),
  )
  await liftOntoTwo()
  expect(said()).toBe("Swap with Pane b")
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toHaveLength(1)
  expect(items(fake)).toEqual(["b", "a"])
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  await act(async () => root.unmount())
})

it.each(
  [true, false].flatMap((previewPanes) =>
    ["cancel", "drop"].flatMap((end) =>
      ["full", "reduced"].map((motion) => ({ previewPanes, end, motion })),
    ),
  ),
)(
  "$motion $end restores glass only for a pane preview ($previewPanes)",
  async ({ previewPanes, end, motion }) => {
    document.documentElement.dataset.motion = motion
    const fake = fakeSource(two())
    const root = await mounted(
      fake,
      options({
        previewPanes,
        copySize: previewPanes ? null : { width: 280, height: 44 },
      }),
    )
    const mark = vi.spyOn(document.documentElement, "toggleAttribute")
    try {
      await liftOntoTwo()
      expect(document.documentElement.hasAttribute(marks.pressing)).toBe(previewPanes)
      if (end === "cancel")
        window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
      pointer("pointerup", 827, 400)
      await frames()
      await frames()
      await frames()
      const released = mark.mock.calls.filter(([name, on]) => name === marks.blur && on)
      expect(released.length > 0).toBe(previewPanes)
      expect(document.documentElement.hasAttribute(marks.blur)).toBe(false)
      expect(document.documentElement.hasAttribute(marks.pressing)).toBe(false)
      expect(host.querySelector(`.${classes.ghost}`)).toBeNull()
      expect(fake.state.drops).toHaveLength(end === "drop" ? 1 : 0)
      expect(items(fake)).toEqual(end === "drop" ? ["b", "a"] : ["a", "b"])
    } finally {
      await act(async () => root.unmount())
      mark.mockRestore()
      delete document.documentElement.dataset.motion
    }
  },
)

it("previews the outcome of the layout the source holds, and commits it through the source in the room the press read", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  expect(said()).toBe("Swap with Pane b")
  pointer("pointerup", 827, 400)
  expect(fake.state.drops).toEqual([])
  await act(
    async () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
  )
  expect(fake.state.drops).toEqual([])
  await frames()
  expect(fake.state.drops).toEqual([
    {
      carried: { kind: "pane", pane: 1 },
      target: 2,
      zone: "center",
      room: { width: 1100, height: 800, spare: 0 },
    },
  ])
  expect(fake.state.measured).toBe(1)
  expect(items(fake)).toEqual(["b", "a"])
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  expect(carrying()).toBe(false)
  await act(async () => root.unmount())
})

it("releases a cancelled preview without staging hidden bodies", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  expect(document.documentElement.hasAttribute(marks.reflow)).toBe(true)
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 827, 400)
  await act(async () => {})
  expect(document.documentElement.hasAttribute(marks.reflow)).toBe(false)
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  await act(
    async () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
  )
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  await frames()
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("commits a drop without staging hidden bodies", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  pointer("pointerup", 827, 400)
  await act(
    async () => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
  )
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  await frames()
  expect(host.querySelector("[data-drag-settling]")).toBeNull()
  expect(fake.state.drops).toHaveLength(1)
  const handoff = animated.filter(
    (asked) =>
      asked.element.classList.contains(classes.ghost) &&
      asked.keyframes.some((frame) => frame.opacity === 0),
  )
  expect(handoff.at(-1)?.duration).toBe(0)
  await act(async () => root.unmount())
})

it("does not commit a drop whose preview no longer holds when its frame runs", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  pointer("pointerup", 827, 400)
  expect(fake.state.drops).toEqual([])
  const layout = fake.layout()
  if (!layout) throw new Error("no layout")
  fake.change({ layout: splitPane(layout, 2, "bottom", "c") })
  await frames()
  expect(fake.state.drops).toEqual([])
  expect(items(fake)).toEqual(["a", "b", "c"])
  expect(fake.state.subscribed).toBe(1)
  await act(async () => root.unmount())
})

it("does not commit a drop after a resize in the frame it waits, and still commits when a watched value is unchanged", async () => {
  const kept = { open: true }
  const resized = fakeSource(two())
  const resizedRoot = await mounted(resized)
  await liftOntoTwo()
  pointer("pointerup", 827, 400)
  window.dispatchEvent(new Event("resize"))
  await frames()
  expect(resized.state.drops).toEqual([])
  expect(items(resized)).toEqual(["a", "b"])
  await act(async () => resizedRoot.unmount())

  const same = fakeSource(two())
  same.state.watched = [kept]
  const sameRoot = await mounted(same)
  await liftOntoTwo()
  pointer("pointerup", 827, 400)
  same.change({ watched: [kept] })
  await frames()
  expect(same.state.drops).toHaveLength(1)
  expect(items(same)).toEqual(["b", "a"])
  await act(async () => sameRoot.unmount())
})

it("does not commit a flick released before the target preview was shown", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  const header = element('[data-drag-pane="1"]')
  const button = document.createElement("button")
  header.append(button)
  const onButton = new PointerEvent("pointerdown", {
    clientX: 60,
    clientY: 16,
    button: 0,
    buttons: 1,
    bubbles: true,
    cancelable: true,
  })
  button.dispatchEvent(onButton)
  expect(onButton.defaultPrevented).toBe(false)
  const down = new PointerEvent("pointerdown", {
    clientX: 60,
    clientY: 16,
    button: 0,
    buttons: 1,
    bubbles: true,
    cancelable: true,
  })
  header.dispatchEvent(down)
  expect(down.isTrusted).toBe(false)
  expect(down.defaultPrevented).toBe(true)
  await painted()
  pointer("pointermove", 90, 40)
  pointer("pointermove", 827, 400)
  pointer("pointerup", 827, 400)
  expect(fake.state.drops).toEqual([])
  await frames()
  expect(fake.state.drops).toEqual([])
  expect(items(fake)).toEqual(["a", "b"])
  expect(said() ?? "").toBe("")
  await liftOntoTwo()
  expect(said()).toBe("Swap with Pane b")
  pointer("pointerup", 827, 400)
  expect(fake.state.drops).toEqual([])
  await frames()
  expect(fake.state.drops).toHaveLength(1)
  await act(async () => root.unmount())
})

it("does not commit a drop whose frame was cancelled by unmount", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  pointer("pointerup", 827, 400)
  await act(async () => root.unmount())
  await frames()
  expect(fake.state.drops).toEqual([])
  expect(fake.state.subscribed).toBe(0)
})

it.each([{ kind: "glass", rebind: true }] as const)(
  "rejects old $kind restoration callbacks (rebound owner: $rebind)",
  async ({ rebind }) => {
    const first = fakeSource(two())
    const root = await mounted(first)
    await liftOntoTwo()
    const request = window.requestAnimationFrame
    const cancel = window.cancelAnimationFrame
    const queued = new Map<number, FrameRequestCallback>()
    let next = 10000
    const control = () => {
      window.requestAnimationFrame = (callback) => {
        const id = next++
        queued.set(id, callback)
        return id
      }
      window.cancelAnimationFrame = (id) => {
        queued.delete(id)
      }
    }
    try {
      control()
      await act(async () =>
        window.dispatchEvent(
          new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
        ),
      )
      const obsolete = [...queued.values()]
      expect(obsolete.length).toBeGreaterThan(0)
      if (rebind) {
        const second = fakeSource(two())
        await act(async () => root.render(<Host fake={second} options={options()} />))
        obsolete.push(...queued.values())
      }
      queued.clear()
      window.requestAnimationFrame = request
      window.cancelAnimationFrame = cancel
      layOut()
      await liftOntoTwo()
      expect(document.documentElement.hasAttribute(marks.pressing)).toBe(true)
      control()
      await act(async () => obsolete.forEach((callback) => callback(performance.now())))
      expect(document.documentElement.hasAttribute(marks.pressing)).toBe(true)
    } finally {
      await act(async () => root.unmount())
      window.requestAnimationFrame = request
      window.cancelAnimationFrame = cancel
      queued.clear()
      document.documentElement.removeAttribute(marks.pressing)
      document.documentElement.removeAttribute(marks.reflow)
    }
  },
)

it.each(["full", "reduced"])("retires %s-motion previews", async (motion) => {
  document.documentElement.dataset.motion = motion
  try {
    const fake = fakeSource(two())
    const root = await mounted(fake, options(), FlippingHost)
    await liftOntoTwo()
    expect(said()).toBe("Swap with Pane b")
    const drawnAt = (key: number) =>
      animated
        .filter(({ element: of }) => of === element(`[data-pane-key="${key}"]`))
        .at(-1)
    expect(String(drawnAt(2)?.keyframes.at(-1)?.transform)).toMatch(
      /^translate\(-554px, 0px\) scale\(1, 1\)$/,
    )
    expect(String(drawnAt(1)?.keyframes.at(-1)?.transform)).toMatch(
      /^translate\(554px, 0px\) scale\(1, 1\)$/,
    )
    expect(drawnAt(2)?.duration).toBe(0)
    expect(
      animated.every(({ keyframes }) =>
        keyframes.every((frame) => frame?.clipPath == null),
      ),
    ).toBe(true)
    const preview = animated.filter(({ element: of }) => of.closest("[data-pane-key]"))
    pointer("pointerup", 827, 400)
    expect(items(fake)).toEqual(["a", "b"])
    await frames()
    expect(items(fake)).toEqual(["b", "a"])
    expect(preview.filter(({ cancelled }) => !cancelled)).toEqual([])
    await act(async () => root.unmount())
  } finally {
    delete document.documentElement.dataset.motion
  }
})

it("keeps a pane preview until the grid paints the drop", async () => {
  const observer = globalThis.ResizeObserver
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  } as typeof ResizeObserver
  const fake = fakeSource(two())
  const root = await mounted(fake, options(), HoldingHost)
  await frames()
  await liftOntoTwo()
  const placed = () => element('[data-pane-key="2"]').style.getPropertyValue("--cx")
  const previewLive = () =>
    animated.some(
      ({ element: of, cancelled }) => of === element('[data-pane-key="2"]') && !cancelled,
    )
  const before = placed()
  expect(before).not.toBe("")
  expect(previewLive()).toBe(true)
  const stepped = holdFrames()
  try {
    pointer("pointerup", 827, 400)
    await act(async () => stepped.run())
    await act(async () => stepped.run())
    expect(fake.state.drops).toHaveLength(1)
    expect(placed()).toBe(before)
    expect(previewLive()).toBe(true)
    await act(async () => stepped.run())
    await act(async () => stepped.run())
    expect(placed()).toBe(before)
    expect(previewLive()).toBe(true)
    await act(async () => stepped.run())
    expect(previewLive()).toBe(false)
    expect(placed()).not.toBe(before)
    await act(async () => root.unmount())
  } finally {
    stepped.restore()
    globalThis.ResizeObserver = observer
  }
})

it("ends at once when a value the source watches changes, and not when it is the same", async () => {
  const kept = { open: true }
  const fake = fakeSource(two())
  fake.state.watched = [kept]
  const root = await mounted(fake)
  await liftOntoTwo()
  fake.change({ watched: [kept] })
  await frames()
  expect(carrying()).toBe(true)
  fake.change({ watched: [{ open: true }] })
  await frames()
  expect(carrying()).toBe(false)
  expect(host.querySelector(`[${marks.waiting}], [${marks.lifted}]`)).toBeNull()
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("ends at once when the panes' arrangement changes under it, but not when only focus moves", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await liftOntoTwo()
  const layout = fake.layout()
  if (!layout) throw new Error("no layout")
  fake.change({ layout: { ...layout, focused: 2 } })
  await frames()
  expect(carrying()).toBe(true)
  fake.change({ layout: splitPane(layout, 2, "bottom", "c") })
  await frames()
  expect(carrying()).toBe(false)
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("makes nothing for a press when the source measures no room, and lifts nothing after", async () => {
  const fake = fakeSource(two(), { room: null })
  const root = await mounted(fake)
  await press(60, 16, element(`[${marks.dragPane}="1"]`))
  expect(fake.state.measured).toBe(1)
  expect(host.querySelector(`.${classes.ghost}`)).toBeNull()
  const selecting = new Event("selectstart", { bubbles: true, cancelable: true })
  element(`[${marks.dragPane}="1"]`).dispatchEvent(selecting)
  expect(selecting.defaultPrevented).toBe(false)
  pointer("pointermove", 90, 40)
  pointer("pointermove", 827, 400)
  await frames()
  expect(carrying()).toBe(false)
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("ends a press, and a drag, the moment the source has no layout", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  pointer("pointerdown", 60, 16, element(`[${marks.dragPane}="1"]`))
  fake.change({ layout: null })
  await painted()
  expect(host.querySelector(`.${classes.ghost}`)).toBeNull()
  pointer("pointermove", 827, 400)
  await frames()
  expect(carrying()).toBe(false)
  pointer("pointerup", 827, 400)
  await frames()
  fake.change({ layout: two() })
  await liftOntoTwo()
  expect(carrying()).toBe(true)
  fake.change({ layout: null })
  await frames()
  expect(carrying()).toBe(false)
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("ends at once when the carried item is no longer held", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await press(10, 10, element("[data-drag-item]"))
  pointer("pointermove", 40, 40)
  pointer("pointermove", 827, 400)
  await frames()
  expect(carrying()).toBe(true)
  fake.state.items.delete("x")
  fake.change({})
  await frames()
  expect(carrying()).toBe(false)
  await act(async () => root.unmount())
})

it("never aims at what the host covers, whatever is under it", async () => {
  const fake = fakeSource(two())
  const root = await mounted(
    fake,
    options({ covered: (scope) => [...scope.querySelectorAll(".cover")] }),
  )
  element(".cover").getBoundingClientRect = () => new DOMRect(700, 300, 300, 200)
  await press(710, 310, element("[data-drag-item]"))
  pointer("pointermove", 740, 340)
  pointer("pointermove", 827, 400)
  await frames()
  expect(said()).toBe("")
  pointer("pointermove", 827, 600)
  await frames()
  expect(said()).toMatch(/Pane b$/)
  pointer("pointermove", 827, 400)
  await frames()
  expect(said()).toBe("")
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("offers no zone while the source says no pane can be aimed at", async () => {
  const fake = fakeSource(two())
  fake.state.targetable = false
  const root = await mounted(fake)
  await liftOntoTwo()
  expect(said()).toBe("")
  expect(host.querySelector(`.${classes.placeholder}`)).toBeNull()
  pointer("pointerup", 827, 400)
  await frames()
  expect(fake.state.drops).toEqual([])
  await act(async () => root.unmount())
})

it("marks the root while a drop would take the host's spare room, and clears it when let go", async () => {
  const fake = fakeSource(singlePane("a"), {
    room: { width: 500, height: 800, spare: 400 },
  })
  const root = await mounted(fake)
  const scope = element("[data-split-grid]").parentElement
  await press(10, 10, element("[data-drag-item]"))
  for (const x of [200, 300, 400, 480]) {
    pointer("pointermove", x, 400)
    await new Promise((resolve) => setTimeout(resolve, 4))
  }
  await frames()
  expect(said()).toBe("Split right of Pane a")
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(true)
  pointer("pointermove", 250, 400)
  await new Promise((resolve) => setTimeout(resolve, 200))
  await frames()
  expect(said()).toBe("Open in place of Pane a")
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(false)
  for (const x of [300, 400, 480]) {
    pointer("pointermove", x, 400)
    await new Promise((resolve) => setTimeout(resolve, 4))
  }
  await frames()
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(true)
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 480, 400)
  await frames()
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(false)
  await press(10, 10, element("[data-drag-item]"))
  for (const x of [200, 300, 400, 480]) {
    pointer("pointermove", x, 400)
    await new Promise((resolve) => setTimeout(resolve, 4))
  }
  await frames()
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(true)
  fake.change({ watched: [{}] })
  await frames()
  expect(scope?.hasAttribute(marks.takesSpare)).toBe(false)
  pointer("pointerup", 480, 400)
  await act(async () => root.unmount())
})

it("carries the host's copy of an item, and a picture of a pane without the host's stripped marks", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake, options({ stripped: ["data-host-mark"] }))
  await press(10, 10, element("[data-drag-item]"))
  pointer("pointermove", 40, 40)
  expect(element(`.${classes.ghost}`).textContent).toBe("copy of x")
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 40, 40)
  await frames()
  element('[data-pane-key="1"]').setAttribute(marks.flying, "")
  element('[data-pane-key="1"]').setAttribute(marks.measuring, "")
  await liftOntoTwo()
  const copy = element(`.${classes.ghost} header`)
  expect(element(`.${classes.ghost} article`).hasAttribute(marks.corner)).toBe(true)
  for (const name of [
    marks.dragPane,
    marks.dragItem,
    marks.carrying,
    marks.lifted,
    marks.flying,
    marks.measuring,
  ])
    expect(element(`.${classes.ghost}`).querySelector(`[${name}]`), name).toBeNull()
  expect(copy.hasAttribute("data-host-mark")).toBe(false)
  expect(copy.hasAttribute("data-drag-pane")).toBe(false)
  expect(element('[data-pane-key="1"] header').hasAttribute("data-host-mark")).toBe(true)
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 827, 400)
  await act(async () => root.unmount())
})

it("clears a sliver's inline clip when a committed drop releases the preview", async () => {
  const finished = Promise.resolve()
  Element.prototype.animate = function (this: Element, keyframes, timing) {
    const asked = {
      element: this,
      keyframes: keyframes as Keyframe[],
      duration: typeof timing === "object" ? timing.duration : timing,
      cancelled: false,
    }
    animated.push(asked)
    return {
      cancel() {
        asked.cancelled = true
      },
      finished,
      id: "",
      effect: { target: asked.element, getComputedTiming: () => ({ progress: 1 }) },
    } as unknown as Animation
  }
  const fake = fakeSource(two())
  const root = await mounted(fake)
  const pane = element('[data-pane-key="2"]')
  const sliver = document.createElement("div")
  sliver.setAttribute("data-sliver", "")
  pane.prepend(sliver)
  await press(60, 16, element('[data-drag-pane="1"]'))
  for (const y of [400, 300, 200, 100, 30]) {
    pointer("pointermove", 827, y)
    await new Promise((resolve) => setTimeout(resolve, 4))
  }
  await frames()
  expect(said()).toBe("Move above Pane b")
  expect(sliver.style.clipPath).not.toBe("")
  pointer("pointerup", 827, 30)
  await frames()
  expect(fake.state.drops).toHaveLength(1)
  expect(sliver.style.clipPath).toBe("")
  await act(async () => root.unmount())
})

it("holds each part of a pane to what it keeps to as a preview reshapes it", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  await press(60, 16, element('[data-drag-pane="1"]'))
  for (const y of [400, 300, 200, 100, 30]) {
    pointer("pointermove", 827, y)
    await new Promise((resolve) => setTimeout(resolve, 4))
  }
  await frames()
  expect(said()).toBe("Move above Pane b")
  const origin = (selector: string) =>
    element(`[data-pane-key="2"] ${selector}`).style.transformOrigin
  expect(origin("[data-split-keeps='top-left']")).toBe("0px 0px")
  expect(origin("[data-split-scroll]")).toBe("273px 0px")
  expect(origin("[data-split-keeps='foot']")).toBe("273px 800px")
  expect(origin("[data-split-through]")).toBe("")
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 827, 30)
  await act(async () => root.unmount())
})

it("copies one screen of what the host marks as scrolling", async () => {
  const fake = fakeSource(two())
  const root = await mounted(fake)
  const scroller = element('[data-pane-key="1"] [data-split-scroll]')
  Object.defineProperty(scroller, "scrollTop", { value: 120 })
  await liftOntoTwo()
  const copied = element(`.${classes.ghost} article > div > div > div`)
  expect(copied.style.transform).toBe("translateY(-120px)")
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  pointer("pointerup", 827, 400)
  await act(async () => root.unmount())
})

it("listens to the source while mounted, and stops when unmounted", async () => {
  const fake = fakeSource(two())
  const root: Root = await mounted(fake)
  expect(fake.state.subscribed).toBe(1)
  await act(async () => root.unmount())
  expect(fake.state.subscribed).toBe(0)
})

it("says each zone as a person would: above and below, left of and right of", () => {
  const outcome = (does: "move" | "split") =>
    ({ does, lands: 1, layout: null, takesSpare: false }) as unknown as Parameters<
      typeof saying
    >[0]
  expect(saying(outcome("split"), "top", "Notes")).toBe("Split above Notes")
  expect(saying(outcome("split"), "bottom", "Notes")).toBe("Split below Notes")
  expect(saying(outcome("split"), "left", "Notes")).toBe("Split left of Notes")
  expect(saying(outcome("move"), "top", "Notes")).toBe("Move above Notes")
  expect(saying(outcome("move"), "right", "Notes")).toBe("Move right of Notes")
})
