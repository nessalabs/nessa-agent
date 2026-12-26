// @vitest-environment jsdom
/**
 * A slide inside a slide moves only by its own difference — measured where
 * everything landed before any slide starts. A browser that draws a newly
 * begun slide at once (WebKit) would otherwise read the carried element back
 * at its column's old place and send it twice as far: a column title then
 * swept under the window's controls.
 */
import { act, useLayoutEffect, useRef, useState } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { curveOf, FlipScope, flyPane } from "./flip"
import { marks } from "./marks"

const firstFrame = () =>
  act(() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve())))

let host: HTMLDivElement
/** Each slide begun: the element and the shift it starts from. */
let begun: { id: string; shift: number }[]
/** What a begun slide adds to where each element is drawn, as WebKit draws it at once. */
const drawnShift = new Map<Element, number>()

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  begun = []
  drawnShift.clear()
  Element.prototype.animate = function (this: Element, keyframes) {
    const first = (keyframes as Keyframe[])[0]
    const shift = Number(/translateX\((-?[\d.]+)px\)/.exec(String(first.transform))?.[1])
    begun.push({ id: (this as HTMLElement).dataset.flipId ?? "", shift })
    drawnShift.set(this, shift)
    return {
      cancel() {},
      finished: new Promise(() => {}),
      id: "",
    } as unknown as Animation
  }
  Element.prototype.getBoundingClientRect = function (this: Element) {
    // Where the page lays it out now: what the render said, as `data-left`.
    let left =
      Number((this as HTMLElement).dataset.left ?? 0) + (drawnShift.get(this) ?? 0)
    for (let at = this.parentElement; at; at = at.parentElement)
      left += drawnShift.get(at) ?? 0
    return { left, top: 0, width: 100, height: 20 } as DOMRect
  }
  // jsdom resolves no custom properties: the motion tokens are read as the stylesheet sets them.
  globalThis.getComputedStyle = () =>
    ({
      getPropertyValue: (name: string) =>
        name === "--desktop-slow" || name === "--desktop-flight" ? "300ms" : "",
    }) as CSSStyleDeclaration
  host = document.createElement("div")
  document.body.append(host)
})

afterEach(() => host.remove())

function Columns({ open }: { open: boolean }) {
  const root = useRef<HTMLDivElement>(null)
  return (
    <FlipScope shape={String(open)} root={root}>
      <div ref={root}>
        {/* The sidebar folds: the list moves 216px left, its title inside it 23px. */}
        <div data-flip="slide" data-flip-id="list" data-left={open ? 216 : 0}>
          <div
            data-flip="slide"
            data-flip-id="column-title"
            data-left={open ? 228 : 205}
          />
        </div>
      </div>
    </FlipScope>
  )
}

it("slides a carried element by its own difference, wherever the browser draws a slide begun", async () => {
  let toggle: () => void = () => {}
  function Window() {
    const [open, setOpen] = useState(true)
    toggle = () => setOpen(false)
    return <Columns open={open} />
  }
  const root = createRoot(host)
  await act(async () => root.render(<Window />))
  await firstFrame()
  await act(async () => toggle())
  expect(begun).toEqual([
    { id: "list", shift: 216 },
    // 23px of its own, not the 216 it is carried as well.
    { id: "column-title", shift: 23 - 216 },
  ])
  await act(async () => root.unmount())
})

/**
 * The sidebar folds with the Agents overview up: the overview's layer slides,
 * and what it covers — inert under it, but still painted — slides with it.
 * Left where it lands, the list stood uncovered beside the sliding layer for
 * the whole fold (`ui/cover.ts`). A column folded away is inert and not
 * covered: it is left where it lands.
 */
it("slides what a cover hides with the cover, and leaves a folded column where it lands", async () => {
  function Covered({ open }: { open: boolean }) {
    const root = useRef<HTMLDivElement>(null)
    return (
      <FlipScope shape={String(open)} root={root}>
        <div ref={root}>
          <div data-flip="slide" data-flip-id="overview" data-left={open ? 216 : 0} />
          <div inert data-under-cover="">
            <div data-flip="slide" data-flip-id="list" data-left={open ? 216 : 0} />
          </div>
          <div inert>
            <div data-flip="slide" data-flip-id="folded" data-left={open ? 216 : 0} />
          </div>
        </div>
      </FlipScope>
    )
  }
  let toggle: () => void = () => {}
  function Window() {
    const [open, setOpen] = useState(true)
    toggle = () => setOpen(false)
    return <Covered open={open} />
  }
  const root = createRoot(host)
  await act(async () => root.render(<Window />))
  await firstFrame()
  await act(async () => toggle())
  expect(begun).toEqual([
    { id: "overview", shift: 216 },
    { id: "list", shift: 216 },
  ])
  await act(async () => root.unmount())
})

it("holds a pane's pinned name where it stands while its pane moves under it", async () => {
  const played = new Map<
    string,
    { frames: Keyframe[]; options: KeyframeAnimationOptions }
  >()
  const animate = Element.prototype.animate
  Element.prototype.animate = function (this: Element, keyframes, options) {
    const id = (this as HTMLElement).dataset.flipId
    if (id)
      played.set(id, {
        frames: keyframes as Keyframe[],
        options: options as KeyframeAnimationOptions,
      })
    return animate.call(this, keyframes, options)
  }
  // A flight shorter than a column's slide, so the name can only match its pane's.
  const style = globalThis.getComputedStyle
  globalThis.getComputedStyle = () =>
    ({
      getPropertyValue: (name: string) =>
        name === "--desktop-flight" ? "200ms" : name === "--desktop-slow" ? "300ms" : "",
    }) as CSSStyleDeclaration
  let open = () => {}
  function Pane() {
    const root = useRef<HTMLDivElement>(null)
    const [railOpen, setRailOpen] = useState(false)
    open = () => setRailOpen(true)
    return (
      <FlipScope shape={String(railOpen)} root={root}>
        <div ref={root}>
          {/* The rail opens: the pane moves 64px right, its name, past the
              window's controls, stays where it is. */}
          <article data-flip="pane" data-flip-id="a" data-left={railOpen ? 64 : 0}>
            <header>
              <div data-flip="slide" data-flip-id="name:a" data-left={230} />
            </header>
          </article>
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  try {
    await act(async () => root.render(<Pane />))
    await firstFrame()
    await act(async () => open())
    // Its pane flies in from 64px left; the name answers it with 64px right: still.
    expect(begun.find(({ id }) => id === "name:a")).toEqual({ id: "name:a", shift: 64 })
    // On the pane's clock and its samples, so the two cancel frame for frame.
    const name = played.get("name:a")
    const pane = played.get("a")
    if (!name || !pane) throw new Error("the pane or its name did not fly")
    expect(name.options).toMatchObject({ duration: 200, easing: "linear" })
    expect(pane.options).toMatchObject({ duration: 200, easing: "linear" })
    // Not a column's slide: `holdStill` must not undo it alone.
    expect(name.options.id).toBeUndefined()
    const x = (frame: Keyframe, pattern: RegExp) =>
      Number(pattern.exec(String(frame.transform))?.[1])
    expect(name.frames).toHaveLength(pane.frames.length)
    name.frames.forEach((frame, i) =>
      expect(
        x(frame, /translateX\((-?[\d.e]+)px\)/) +
          x(pane.frames[i], /translate\((-?[\d.e]+)px/),
      ).toBeCloseTo(0, 6),
    )
  } finally {
    Element.prototype.animate = animate
    globalThis.getComputedStyle = style
    await act(async () => root.unmount())
  }
})

it("reads where every pane landed before any flight starts, so the page lays out once", async () => {
  const log: ("read" | "write")[] = []
  const animate = Element.prototype.animate
  Element.prototype.animate = function (this: Element, ...args) {
    log.push("write")
    return animate.apply(this, args)
  }
  const rect = Element.prototype.getBoundingClientRect
  Element.prototype.getBoundingClientRect = function (this: Element) {
    if (this.hasAttribute("data-pane")) log.push("read")
    return rect.call(this)
  }
  const offsetTop = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetTop")
  Object.defineProperty(HTMLElement.prototype, "offsetTop", {
    configurable: true,
    get(this: HTMLElement) {
      if (this.parentElement?.hasAttribute("data-pane")) log.push("read")
      return 0
    },
  })
  let swap: () => void = () => {}
  function Panes() {
    const root = useRef<HTMLDivElement>(null)
    const [swapped, setSwapped] = useState(false)
    swap = () => setSwapped(true)
    return (
      <FlipScope shape={String(swapped)} root={root}>
        <div ref={root}>
          {["a", "b"].map((id, index) => (
            <article
              key={id}
              data-pane
              data-flip="pane"
              data-flip-id={id}
              data-left={(swapped ? 1 - index : index) * 500}
            >
              <header className="workspace-pane-header" data-split-keeps="top-left" />
              <div className="workspace-pane-body" />
            </article>
          ))}
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  await act(async () => root.render(<Panes />))
  await firstFrame()
  log.length = 0
  await act(async () => swap())
  expect(log).toContain("write")
  expect(log.join(" ")).toMatch(/^(read )+(write ?)+$/)
  Element.prototype.animate = animate
  Element.prototype.getBoundingClientRect = rect
  if (offsetTop) Object.defineProperty(HTMLElement.prototype, "offsetTop", offsetTop)
  await act(async () => root.unmount())
})

it("reads counter-scale offsets only for panes that move", async () => {
  const offsetTop = Object.getOwnPropertyDescriptor(HTMLElement.prototype, "offsetTop")
  const read: string[] = []
  Object.defineProperty(HTMLElement.prototype, "offsetTop", {
    configurable: true,
    get(this: HTMLElement) {
      const id = this.parentElement?.dataset.flipId
      if (id) read.push(id)
      return 0
    },
  })
  let change = () => {}
  function Panes() {
    const root = useRef<HTMLDivElement>(null)
    const [changed, setChanged] = useState(false)
    change = () => setChanged(true)
    return (
      <FlipScope shape={String(changed)} root={root}>
        <div ref={root}>
          <article data-flip="pane" data-flip-id="still" data-left={0}>
            <div />
          </article>
          <article data-flip="pane" data-flip-id="moving" data-left={changed ? 200 : 100}>
            <div />
          </article>
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  try {
    await act(async () => root.render(<Panes />))
    await firstFrame()
    read.length = 0
    await act(async () => change())
    expect(read).toEqual(["moving"])
  } finally {
    await act(async () => root.unmount())
    if (offsetTop) Object.defineProperty(HTMLElement.prototype, "offsetTop", offsetTop)
  }
})

it("does not resolve flight styles after a shape update that moves nothing", async () => {
  const style = globalThis.getComputedStyle
  let after = 0
  globalThis.getComputedStyle = (element) => {
    if ((element as HTMLElement).dataset.changed === "true") after++
    return style(element)
  }
  let change = () => {}
  function Panes() {
    const root = useRef<HTMLDivElement>(null)
    const [changed, setChanged] = useState(false)
    change = () => setChanged(true)
    return (
      <FlipScope shape={String(changed)} root={root}>
        <div ref={root} data-changed={String(changed)}>
          <article data-flip="pane" data-flip-id="still" data-left={0}>
            <div />
          </article>
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  try {
    await act(async () => root.render(<Panes />))
    await firstFrame()
    await act(async () => change())
    expect(after).toBe(0)
    expect(begun).toEqual([])
  } finally {
    await act(async () => root.unmount())
    globalThis.getComputedStyle = style
  }
})

it("retires interrupted flights without delayed body restoration, including a replaced root", async () => {
  const finish: (() => void)[] = []
  const cancel = vi.fn()
  Element.prototype.animate = () =>
    ({
      cancel,
      finished: new Promise<void>((resolve) => finish.push(resolve)),
    }) as unknown as Animation
  function Panes({ phase, rebound = false }: { phase: number; rebound?: boolean }) {
    const scope = useRef<HTMLDivElement>(null)
    return (
      <FlipScope shape={String(phase)} root={scope}>
        <div key={String(rebound)} ref={scope}>
          {["a", "b"].map((id, index) => (
            <article
              key={id}
              data-pane-key={id}
              data-flip="pane"
              data-flip-id={id}
              data-left={((index + phase) % 2) * 100}
            >
              <div>Conversation stays mounted</div>
            </article>
          ))}
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  try {
    await act(async () => root.render(<Panes phase={0} />))
    await firstFrame()
    const body = host.querySelector("article > div")
    await act(async () => root.render(<Panes phase={1} />))
    const firstEnd = finish.length
    await act(async () => root.render(<Panes phase={2} />))
    expect(host.querySelector("article > div")).toBe(body)
    await act(async () => finish.slice(0, firstEnd).forEach((resolve) => resolve()))
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(true)
    await act(async () => finish.slice(firstEnd).forEach((resolve) => resolve()))
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(false)
    expect(host.querySelector(`[${marks.flying}]`)).toBeNull()
    await act(async () => root.render(<Panes phase={3} />))
    const beforeRebind = finish.length
    const old = host.firstElementChild
    if (!old) throw new Error("missing scope")
    await act(async () => root.render(<Panes phase={4} rebound />))
    expect(finish).toHaveLength(beforeRebind)
    expect(old.hasAttribute(marks.flipping)).toBe(false)
    await act(async () => finish.forEach((resolve) => resolve()))
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(false)
    expect(cancel).toHaveBeenCalled()
  } finally {
    await act(async () => root.unmount())
  }
})

it("lands a zero-duration shape without geometry reads and cancels an earlier flight", async () => {
  const style = globalThis.getComputedStyle
  let duration = "0ms"
  globalThis.getComputedStyle = () =>
    ({ getPropertyValue: () => duration }) as unknown as CSSStyleDeclaration
  const rect = vi.spyOn(Element.prototype, "getBoundingClientRect")
  const cancel = vi.fn()
  const finish: (() => void)[] = []
  Element.prototype.animate = () =>
    ({
      cancel,
      finished: new Promise<void>((resolve) => finish.push(resolve)),
    }) as unknown as Animation
  function Pane({ phase }: { phase: number }) {
    const scope = useRef<HTMLDivElement>(null)
    return (
      <FlipScope shape={String(phase)} root={scope}>
        <div ref={scope}>
          <article data-flip="pane" data-flip-id="a" data-left={phase * 100}>
            <div>Conversation stays mounted</div>
          </article>
        </div>
      </FlipScope>
    )
  }
  const root = createRoot(host)
  try {
    await act(async () => root.render(<Pane phase={0} />))
    await firstFrame()
    const body = host.querySelector("article > div")
    await act(async () => root.render(<Pane phase={1} />))
    expect(rect).not.toHaveBeenCalled()
    expect(finish).toHaveLength(0)
    duration = "300ms"
    await act(async () => root.render(<Pane phase={2} />))
    expect(finish.length).toBeGreaterThan(0)
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(true)
    const flying = finish.length
    duration = "0ms"
    rect.mockClear()
    await act(async () => root.render(<Pane phase={3} />))
    expect(rect).not.toHaveBeenCalled()
    expect(finish).toHaveLength(flying)
    expect(cancel).toHaveBeenCalledTimes(flying)
    expect(host.querySelector("article > div")).toBe(body)
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(false)
    expect(host.querySelector(`[${marks.flying}], [${marks.measuring}]`)).toBeNull()
    await act(async () => finish.forEach((resolve) => resolve()))
    expect(host.firstElementChild?.hasAttribute(marks.flipping)).toBe(false)
    expect(host.querySelector("article > div")).toBe(body)
  } finally {
    await act(async () => root.unmount())
    rect.mockRestore()
    globalThis.getComputedStyle = style
  }
})

it("resizes a pane and its header by transform without fading its content", () => {
  const pane = document.createElement("article")
  const header = document.createElement("header")
  header.setAttribute(marks.keeps, "top-left")
  pane.append(header)
  const frames: Keyframe[][] = []
  Element.prototype.animate = (_keyframes) => {
    frames.push(_keyframes as Keyframe[])
    return { cancel() {}, finished: new Promise(() => {}) } as unknown as Animation
  }
  flyPane(
    {
      pane,
      to: { left: 0, top: 0, width: 500, height: 400 } as DOMRect,
      children: [{ element: header, top: 0 }],
    },
    { left: 100, top: 0, width: 800, height: 400 } as DOMRect,
    300,
  )
  expect(frames).toHaveLength(2)
  expect(
    frames.every((animation) => animation.every((frame) => frame.opacity === undefined)),
  ).toBe(true)
})

it("samples a cubic-bezier as the browser does, ends included", () => {
  const ease = curveOf("cubic-bezier(0.32, 0.72, 0, 1)")
  expect(ease(0)).toBe(0)
  expect(ease(1)).toBe(1)
  // Monotone, and well past halfway by the middle: an ease-out.
  const samples = [0.1, 0.25, 0.5, 0.75, 0.9].map(ease)
  expect(samples).toEqual([...samples].sort((a, b) => a - b))
  expect(ease(0.5)).toBeGreaterThan(0.8)
  // Linear is the identity.
  expect(curveOf("cubic-bezier(0, 0, 1, 1)")(0.3)).toBeCloseTo(0.3, 2)
})

describe("a region", () => {
  const played = new Map<string, Keyframe[]>()
  const rect = Element.prototype.getBoundingClientRect
  const style = globalThis.getComputedStyle

  beforeEach(() => {
    played.clear()
    Element.prototype.animate = function (this: Element, keyframes) {
      played.set((this as HTMLElement).dataset.flipId ?? "", keyframes as Keyframe[])
      return { cancel() {}, finished: new Promise(() => {}) } as unknown as Animation
    }
    Element.prototype.getBoundingClientRect = function (this: HTMLElement) {
      const left = Number(this.dataset.left ?? 0)
      return { left, right: 1000, top: 0, width: 1000 - left, height: 400 } as DOMRect
    }
    globalThis.getComputedStyle = () =>
      ({
        position: "static",
        flexGrow: "1",
        marginLeft: "0px",
        marginRight: "8px",
        transform: "none",
        getPropertyValue: () => "300ms",
      }) as unknown as CSSStyleDeclaration
  })

  afterEach(() => {
    Element.prototype.getBoundingClientRect = rect
    globalThis.getComputedStyle = style
  })

  async function change(...changes: { shape: string; columns: string; left: number }[]) {
    function Page({
      shape,
      columns,
      left,
    }: {
      shape: string
      columns: string
      left: number
    }) {
      const scope = useRef<HTMLDivElement>(null)
      return (
        <FlipScope shape={shape} columns={columns} root={scope}>
          <div ref={scope}>
            <aside
              aria-hidden={columns === "closed"}
              data-flip="slide"
              data-flip-docked="left"
              data-flip-id="sidebar"
              data-left={left - 240}
            />
            <div data-flip="region" data-flip-id="page" data-left={left}>
              <article data-flip="pane" data-flip-id="pane" data-left={left} />
            </div>
          </div>
        </FlipScope>
      )
    }
    const root = createRoot(host)
    await act(async () => root.render(<Page shape="one" columns="open" left={240} />))
    await firstFrame()
    for (const next of changes) {
      played.clear()
      await act(async () => root.render(<Page {...next} />))
    }
    await act(async () => root.unmount())
  }

  it("lands at once when it changes before its first frame, with no place to leave", async () => {
    const slide = { transitionProperty: "transform", finish: vi.fn() }
    function Page() {
      const scope = useRef<HTMLDivElement>(null)
      const [open, setOpen] = useState(true)
      useLayoutEffect(() => setOpen(false), [])
      return (
        <FlipScope shape="one" columns={String(open)} root={scope}>
          <div ref={scope}>
            <aside
              ref={(aside) => {
                if (aside) aside.getAnimations = () => [slide as unknown as Animation]
              }}
              data-flip="slide"
            />
            <div data-flip="region" data-flip-id="page" data-left={open ? 240 : 0} />
          </div>
        </FlipScope>
      )
    }
    const root = createRoot(host)
    await act(async () => root.render(<Page />))
    expect(played.size).toBe(0)
    expect(slide.finish).toHaveBeenCalledOnce()
    await act(async () => root.unmount())
  })

  it("takes a folded column's room by its edge, laying out its pane with it", async () => {
    await change({ shape: "one", columns: "closed", left: 0 })
    const frames = played.get("page")
    expect(frames?.[0]).toEqual({ marginLeft: "240px" })
    expect(frames?.at(-1)).toEqual({ marginLeft: "0px" })
    expect([...played.keys()]).toEqual(["page", "sidebar"])
  })

  it("lands at once when the panes themselves change, and the pane flies", async () => {
    await change({ shape: "two", columns: "closed", left: 0 })
    expect(played.has("page")).toBe(false)
    expect(played.get("pane")?.[0].transform).toBe("translate(120px, 0px) scale(0.76, 1)")
  })

  it("carries a sidebar on its way out through a change of panes", async () => {
    await change(
      { shape: "one", columns: "closed", left: 100 },
      { shape: "two", columns: "closed", left: 0 },
    )
    expect(played.get("sidebar")?.[0]).toEqual({ translate: "100px" })
    expect(played.get("sidebar")?.at(-1)).toEqual({ translate: "0px" })
  })

  it("carries panes in flight on when a sidebar folds under them", async () => {
    await change(
      { shape: "two", columns: "open", left: 100 },
      { shape: "two", columns: "closed", left: 0 },
    )
    expect(played.has("page")).toBe(false)
    expect(played.get("pane")?.[0].transform).toBe("translate(50px, 0px) scale(0.9, 1)")
  })
})

it.each(["same", "changed"])(
  "holds a folding column's own transition with the flight, then starts both, the panes %s",
  async (shape) => {
    const frames: FrameRequestCallback[] = []
    const frame = vi
      .spyOn(globalThis, "requestAnimationFrame")
      .mockImplementation((callback) => frames.push(callback))
    const flights: { playbackRate: number }[] = []
    Element.prototype.animate = () => {
      const flight = { playbackRate: 1, cancel() {}, finished: new Promise(() => {}) }
      flights.push(flight)
      return flight as unknown as Animation
    }
    const updateTiming = vi.fn()
    const setKeyframes = vi.fn()
    const slide = {
      transitionProperty: "transform",
      playbackRate: 1,
      effect: {
        updateTiming,
        setKeyframes,
        getKeyframes: () => [{ transform: "none" }, { transform: "translateX(-248px)" }],
      },
    }
    const other = { animationName: "pulse", playbackRate: 1 }
    const style = globalThis.getComputedStyle
    globalThis.getComputedStyle = () =>
      ({
        getPropertyValue: (name: string) =>
          ({ "--desktop-drawer": "200ms", "--desktop-flight": "300ms" })[name] ?? "240ms",
      }) as unknown as CSSStyleDeclaration
    function Page({ open }: { open: boolean }) {
      const scope = useRef<HTMLDivElement>(null)
      return (
        <FlipScope shape={open ? "same" : shape} columns={String(open)} root={scope}>
          <div ref={scope}>
            <aside
              aria-hidden={!open}
              data-flip-docked="left"
              data-left={open ? 0 : -248}
              data-flip="slide"
              data-flip-id="sidebar"
              ref={(node) => {
                if (node) Object.assign(node, { getAnimations: () => [slide, other] })
              }}
            />
            <div data-flip="slide" data-flip-id="list" data-left={open ? 240 : 0} />
          </div>
        </FlipScope>
      )
    }
    const root = createRoot(host)
    try {
      await act(async () => root.render(<Page open />))
      frames.splice(0).forEach((run) => run(0))
      await act(async () => root.render(<Page open={false} />))
      const moving = [...flights, slide]
      expect(flights).toHaveLength(2)
      expect(moving.every((each) => each.playbackRate === 0)).toBe(true)
      expect(updateTiming).toHaveBeenCalledWith({
        duration: shape === "same" ? 200 : 300,
      })
      expect(setKeyframes.mock.calls).toEqual([
        [[{ transform: "translateX(-248px)" }, { transform: "translateX(-248px)" }]],
      ])
      expect(other.playbackRate).toBe(1)
      frames.splice(0).forEach((run) => run(16))
      expect(moving.every((each) => each.playbackRate === 0)).toBe(true)
      frames.splice(0).forEach((run) => run(32))
      expect(moving.every((each) => each.playbackRate === 1)).toBe(true)
    } finally {
      await act(async () => root.unmount())
      frame.mockRestore()
      globalThis.getComputedStyle = style
    }
  },
)
