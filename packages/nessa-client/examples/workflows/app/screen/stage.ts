import type {
  WorkflowForm,
  WorkflowLink,
  WorkflowPlace,
  WorkflowRun,
  WorkflowStarts,
  WorkflowStep,
} from "@nessa/client"

import type { Mode } from "../desk"
import {
  chooses,
  exitsOf,
  leavingBy,
  linkKey,
  stepOf,
  whyNoLink,
  type Exit,
} from "../model/form"
import {
  beginning,
  curve,
  hue,
  places,
  pointOn,
  type Curve,
  type Point,
} from "../model/map"
import { allLit, isFilling, isGoing, litAfter, seenStep, type Lit } from "../model/run"
import { startsMark, startsWords } from "../model/when"
import { label, spoken, stepNote } from "../model/words"
import { drag, icon, iconButton, make } from "./make"
import { here } from "./starts"

export interface StageView {
  readonly workflowId: string
  readonly form: WorkflowForm
  readonly mode: Mode
  readonly run: WorkflowRun | undefined
  readonly starts: WorkflowStarts | undefined
}

export interface StageParts {
  readonly flow: HTMLElement
  readonly theme: () => "light" | "dark"
  readonly still: () => boolean
  readonly press: (stepId: string) => void
  readonly background: () => void
  readonly moveStarts: () => void
  readonly move: (stepId: string, place: WorkflowPlace) => void
  readonly connect: (exit: Exit, to: string) => void
  readonly pulled: (exit: Exit, at: Point, byKeys: boolean) => void
  readonly insert: (link: WorkflowLink, at: Point) => void
  readonly says: (words: string | undefined) => void
  readonly moved: () => void
}

export type Stage = ReturnType<typeof openStage>

const GLOW: readonly (readonly [width: number, alpha: number])[] = [
  [56, 0.014],
  [48, 0.016],
  [41, 0.018],
  [34.5, 0.021],
  [28.5, 0.026],
  [23, 0.032],
  [18, 0.042],
  [13.5, 0.06],
  [9.5, 0.09],
  [6, 0.16],
]
const NARROW = 700
const SMALLEST = 0.1
const FIRST_SMALLEST = 0.85
const LARGEST = 1.8
const ROOM_BELOW = 84

const within = (value: number, least: number, most: number) =>
  Math.max(least, Math.min(most, value))

interface Camera {
  x: number
  y: number
  scale: number
}

interface Drawn {
  readonly element: HTMLElement
  readonly picture: HTMLElement
  readonly name: HTMLElement
  readonly note: HTMLElement
  half: Point
  ports: string
}

interface Tied {
  readonly add: HTMLElement
  readonly says: HTMLElement | undefined
}

export function openStage(parts: StageParts) {
  const { flow } = parts
  const canvas = make("canvas")
  canvas.setAttribute("aria-hidden", "true")
  const world = make("div", { className: "world" })
  flow.prepend(make("div", { className: "field" }, canvas, world))
  const pen = canvas.getContext("2d")

  let view: StageView | undefined
  let placed: ReadonlyMap<string, WorkflowPlace> = new Map()
  let lit: Lit = new Map()
  let width = 0
  let height = 0
  let downwards = false
  let camera: Camera = { x: 0, y: 0, scale: 1 }
  let aim: Camera | undefined
  let follows = true
  let nodeScale = 1
  let left = 0
  let span: readonly [number, number] = [0, 900]
  let held: { readonly stepId: string; at: WorkflowPlace } | undefined
  let pulling: { readonly exit: Exit; at: Point } | undefined
  let awaits = 0
  let last = 0
  let hidden: string | undefined
  let writing: string | undefined
  let endWriting: (() => void) | undefined
  const drawn = new Map<string, Drawn>()
  let home: (() => void) | undefined
  let top = 0
  const tied = new Map<string, Tied>()

  const placeOf = (stepId: string): WorkflowPlace =>
    held?.stepId === stepId ? held.at : (placed.get(stepId) ?? { x: 0, y: 0 })
  const onWorld = ({ x, y }: WorkflowPlace): Point =>
    downwards ? [y * 1.75, x * 0.46] : [x, y]
  const offWorld = ([x, y]: Point): WorkflowPlace =>
    downwards ? { x: y / 0.46, y: x / 1.75 } : { x, y }
  const colourAt = (x: number) => hue((x - span[0]) / (span[1] - span[0]), parts.theme())
  const paint = (x: number) => `rgb(${colourAt(x).join(" ")})`
  const halfOf = (stepId: string): Point => {
    const [x, y] = drawn.get(stepId)?.half ?? [80, 24]
    return [x * nodeScale, y * nodeScale]
  }

  const flipped = (stepId: string): boolean => {
    const end = (when: "yes" | "no") =>
      view?.form.links.find((link) => link.from === stepId && link.when === when)?.to
    const [yes, no] = [end("yes"), end("no")]
    return yes !== undefined && no !== undefined && placeOf(yes).y > placeOf(no).y
  }

  const leaves = ({ from, when }: Exit): Point => {
    const [x, y] = onWorld(placeOf(from))
    const [halfWide, halfHigh] = halfOf(from)
    const up = (when === "yes") !== flipped(from)
    const aside = when === undefined ? 0 : (up ? -15 : 15) * nodeScale
    return downwards ? [x + aside * 2, y + halfHigh] : [x + halfWide, y + aside]
  }

  const arrives = (stepId: string): Point => {
    const [x, y] = onWorld(placeOf(stepId))
    const [halfWide, halfHigh] = halfOf(stepId)
    return downwards ? [x, y - halfHigh] : [x - halfWide, y]
  }

  const lineOf = (link: WorkflowLink): Curve =>
    curve(leaves(link), arrives(link.to), downwards)

  const stroke = (
    line: Curve,
    lineWidth: number,
    style: string | CanvasGradient,
    alpha: number,
  ) => {
    if (!pen) return
    pen.lineWidth = lineWidth
    pen.strokeStyle = style
    pen.globalAlpha = alpha
    pen.beginPath()
    pen.moveTo(...line[0])
    pen.bezierCurveTo(...line[1], ...line[2], ...line[3])
    pen.stroke()
  }

  const thread = (whole: Curve, from: number, to: number, so: number, breath: number) => {
    if (!pen) return
    const isDark = parts.theme() === "dark"
    if (so < 1) stroke(whole, 2.2, isDark ? "#4a4a52" : "#cfcfd6", 1)
    if (so <= 0) return
    const line = so < 1 ? beginning(whole, so) : whole
    const colours = pen.createLinearGradient(...whole[0], ...whole[3])
    for (let stop = 0; stop <= 3; stop += 1)
      colours.addColorStop(stop / 3, paint(from + ((to - from) * stop) / 3))
    pen.globalCompositeOperation = isDark ? "lighter" : "multiply"
    for (const [wide, alpha] of GLOW)
      stroke(line, wide, colours, alpha * breath * (isDark ? 1.15 : 0.9))
    pen.globalCompositeOperation = "source-over"
    stroke(line, 3, colours, 1)
    if (isDark) stroke(line, 1.1, "#fff", 0.55)
  }

  const draw = (seconds: number) => {
    if (!pen || !view) return
    const dense = Math.min(window.devicePixelRatio || 1, 2)
    pen.setTransform(1, 0, 0, 1, 0, 0)
    pen.clearRect(0, 0, canvas.width, canvas.height)
    const { x, y, scale } = camera
    pen.setTransform(dense * scale, 0, 0, dense * scale, dense * x, dense * y)
    pen.lineCap = "round"
    const plain = view.mode === "build" || !view.run
    const soFar = (link: WorkflowLink) => (plain ? 1 : (lit.get(linkKey(link)) ?? 0))
    const links = [...view.form.links].sort((a, b) => soFar(a) - soFar(b))
    links.forEach((link, index) => {
      const breath = breathes() ? 0.86 + 0.14 * Math.sin(seconds * 1.3 + index) : 0.93
      const [from, to] = [placeOf(link.from).x, placeOf(link.to).x]
      thread(lineOf(link), from, to, soFar(link), breath)
    })
    if (pulling) {
      const from = placeOf(pulling.exit.from).x
      const line = curve(leaves(pulling.exit), pulling.at, downwards)
      thread(line, from, from + 250, 1, 1)
    }
    pen.globalAlpha = 1
  }

  const breathes = () => view?.mode === "watch" && isGoing(view.run) && !parts.still()

  const setPlace = (element: HTMLElement, [x, y]: Point) => {
    element.style.left = `${x}px`
    element.style.top = `${y}px`
  }

  const setLines = () => {
    if (!view) return
    for (const link of view.form.links) {
      const tie = tied.get(linkKey(link))
      if (!tie) continue
      const line = lineOf(link)
      const long = Math.hypot(line[3][0] - line[0][0], line[3][1] - line[0][1])
      if (tie.says) setPlace(tie.says, pointOn(line, within(44 / long, 0.12, 0.34)))
      setPlace(tie.add, pointOn(line, tie.says ? 0.62 : 0.5))
    }
  }

  const showNow = (now: number) => {
    const { x, y, scale } = camera
    world.style.transform = `translate(${x}px, ${y}px) scale(${scale})`
    setLines()
    draw(now / 1000)
    parts.moved()
  }

  const frame = (now: number) => {
    awaits = 0
    const seconds = last === 0 ? 0 : Math.min(0.05, (now - last) / 1000)
    last = now
    if (view?.mode === "watch")
      lit = parts.still()
        ? allLit(view.form, view.run)
        : litAfter(view.form, view.run, lit, seconds)
    if (aim) {
      const part = parts.still() ? 1 : 1 - Math.exp(-Math.max(seconds, 0.008) * 9)
      camera = {
        x: camera.x + (aim.x - camera.x) * part,
        y: camera.y + (aim.y - camera.y) * part,
        scale: camera.scale + (aim.scale - camera.scale) * part,
      }
      const near = Math.abs(aim.x - camera.x) + Math.abs(aim.y - camera.y) < 0.3
      if (near && Math.abs(aim.scale - camera.scale) < 0.001) {
        camera = aim
        aim = undefined
      }
    }
    const scaled = within(0.72 / camera.scale, 1, 1.1)
    if (scaled !== nodeScale) {
      nodeScale = scaled
      world.style.setProperty("--node-scale", String(scaled))
    }
    showNow(now)
    if (aim || isFilling(lit) || breathes()) wake()
    else last = 0
  }

  const wake = () => {
    if (awaits === 0) awaits = requestAnimationFrame(frame)
  }

  const middle = (): Point => [width / 2 + left / 2, (height - ROOM_BELOW) / 2]

  const seeAll = (smallest = SMALLEST) => {
    if (!view) return
    const points = view.form.steps.map(({ stepId }) => {
      const [x, y] = onWorld(placeOf(stepId))
      const [wide, high] = halfOf(stepId)
      return [x - wide, y - high, x + wide, y + high] as const
    })
    const least = (at: 0 | 1) => Math.min(...points.map((point) => point[at]))
    const most = (at: 2 | 3) => Math.max(...points.map((point) => point[at]))
    const [x0, y0, x1, y1] = [least(0), least(1), most(2), most(3)]
    const wide = Math.max(80, width - left - 90)
    const high = Math.max(80, height - (downwards ? 190 : 130))
    const fits = Math.min(wide / (x1 - x0), high / (y1 - y0))
    const scale = within(fits, smallest, 1)
    const [x, y] = middle()
    aim = {
      scale,
      x: Math.max(x - ((x0 + x1) / 2) * scale, left + 45 - x0 * scale),
      y: Math.max(y - ((y0 + y1) / 2) * scale, (downwards ? 90 : 45) - y0 * scale),
    }
    wake()
  }

  const lookAt = (stepIds: readonly string[], least = 0.85) => {
    home = undefined
    const points = stepIds
      .filter((id) => placed.has(id))
      .map((id) => onWorld(placeOf(id)))
    if (points.length === 0) return
    const mean = (at: 0 | 1) =>
      points.reduce((sum, point) => sum + point[at], 0) / points.length
    const scale = Math.max(camera.scale, least)
    const [x, y] = middle()
    aim = { scale, x: x - mean(0) * scale, y: y - mean(1) * scale }
    wake()
  }

  const bringIn = (stepId: string) => {
    const { x, y, scale } = aim ?? camera
    const at = onWorld(placeOf(stepId))
    const [across, down] = [at[0] * scale + x, at[1] * scale + y]
    const isSeen =
      across > left + 40 && across < width - 40 && down > 30 && down < height - ROOM_BELOW
    if (isSeen) return
    follows = false
    lookAt([stepId], 0)
  }

  const zoomBy = (times: number, at: Point = [width / 2, height / 2], now = false) => {
    home = undefined
    const from = now ? camera : (aim ?? camera)
    const scale = within(from.scale * times, SMALLEST, LARGEST)
    const by = scale / from.scale
    const next = {
      scale,
      x: at[0] - (at[0] - from.x) * by,
      y: at[1] - (at[1] - from.y) * by,
    }
    if (now) {
      camera = next
      aim = undefined
    } else aim = next
    follows = false
    wake()
  }

  const inFlow = (event: {
    readonly clientX: number
    readonly clientY: number
  }): Point => {
    const box = flow.getBoundingClientRect()
    return [event.clientX - box.left, event.clientY - box.top]
  }
  const toWorld = ([x, y]: Point): Point => [
    (x - camera.x) / camera.scale,
    (y - camera.y) / camera.scale,
  ]

  const under = (at: Point, not: string) =>
    view?.form.steps.find(({ stepId }) => {
      if (stepId === not) return false
      const [x, y] = onWorld(placeOf(stepId))
      const [wide, high] = halfOf(stepId)
      return Math.abs(at[0] - x) < wide + 14 && Math.abs(at[1] - y) < high + 14
    })?.stepId

  const nameOf = (stepId: string) => {
    const step = view && stepOf(view.form, stepId)
    return step ? label(step) : ""
  }

  const whyNot = {
    circle: "That would go round in a circle",
    there: "They are already connected",
    start: "The start always comes first",
  }

  const pull = (event: PointerEvent, exit: Exit) => {
    event.stopPropagation()
    event.preventDefault()
    if (event.button !== 0 || !view) return
    const from: Point = [event.clientX, event.clientY]
    let over: string | undefined
    let went = false
    const mark = (next: string | undefined) => {
      if (over !== undefined) drawn.get(over)?.element.classList.remove("hit")
      over = next
      if (over !== undefined) drawn.get(over)?.element.classList.add("hit")
    }
    drag(
      event,
      (now) => {
        if (!went && Math.hypot(now.clientX - from[0], now.clientY - from[1]) < 6) return
        went = true
        aim = undefined
        const at = toWorld(inFlow(now))
        pulling = { exit, at }
        mark(under(at, exit.from))
        const refused = over !== undefined && view && whyNoLink(view.form, exit, over)
        parts.says(
          over === undefined
            ? "Let go to choose what happens next"
            : refused
              ? whyNot[refused]
              : `${nameOf(over)} happens after ${nameOf(exit.from)}`,
        )
        wake()
      },
      (ended) => {
        const onto = over
        mark(undefined)
        parts.says(undefined)
        if (ended.type === "pointercancel" || onto !== undefined) {
          pulling = undefined
          wake()
          if (onto !== undefined && ended.type !== "pointercancel")
            parts.connect(exit, onto)
          return
        }
        if (!went) {
          const { x, y } = placeOf(exit.from)
          const beside = view ? leavingBy(view.form, exit).length * 96 : 0
          const aside = exit.when === "yes" ? -70 : exit.when === "no" ? 70 : beside
          pulling = { exit, at: onWorld({ x: x + 265, y: y + aside }) }
        }
        wake()
        if (pulling) parts.pulled(exit, pulling.at, false)
      },
    )
  }

  const grab = (event: PointerEvent, stepId: string) => {
    if (event.button !== 0) return
    event.stopPropagation()
    if (writing === stepId) return
    holdStep(event, stepId, parts.moveStarts, () => parts.press(stepId))
  }

  const holdStep = (
    event: PointerEvent,
    stepId: string,
    starts: () => void,
    pressed: () => void,
  ) => {
    const from = placeOf(stepId)
    const start = { ...camera }
    let went = false
    drag(
      event,
      (now) => {
        const across = now.clientX - event.clientX
        const down = now.clientY - event.clientY
        if (!went) {
          if (Math.hypot(across, down) < 5) return
          went = true
          aim = undefined
          follows = false
          if (view?.mode === "build") starts()
        }
        if (view?.mode === "build") {
          const by = offWorld([across / camera.scale, down / camera.scale])
          held = { stepId, at: { x: from.x + by.x, y: from.y + by.y } }
          const node = drawn.get(stepId)
          if (node) setPlace(node.element, onWorld(held.at))
        } else camera = { ...start, x: start.x + across, y: start.y + down }
        wake()
      },
      (ended) => {
        const at = held?.at
        held = undefined
        if (!went) {
          if (ended.type !== "pointercancel") pressed()
        } else if (at) parts.move(stepId, at)
      },
    )
  }

  const makeNode = (step: WorkflowStep): Drawn => {
    const name = make("b")
    const note = make("small")
    const words = make("span", { className: "words" }, name, note)
    const picture = make("span", { className: "picture" }, icon(step.kind))
    const element = make(
      "div",
      { className: `node ${step.kind}`, tabIndex: 0 },
      picture,
      words,
    )
    const { stepId } = step
    element.dataset.step = stepId
    element.setAttribute("role", "button")
    element.addEventListener("pointerdown", (event) => grab(event, stepId))
    element.addEventListener("keydown", (event) => {
      if (event.target !== element || (event.key !== "Enter" && event.key !== " ")) return
      event.preventDefault()
      parts.press(stepId)
    })
    element.addEventListener("focusin", () => {
      if (element.querySelector(":focus-visible") || element.matches(":focus-visible"))
        bringIn(stepId)
    })
    world.append(element)
    return { element, picture, name, note, half: [80, 24], ports: "" }
  }

  const setPorts = (node: Drawn, step: WorkflowStep) => {
    if (!view) return
    const { form } = view
    const turned = flipped(step.stepId)
    const exits = exitsOf(step).map((exit) => ({
      exit,
      free: leavingBy(form, exit).length === 0,
    }))
    const now = JSON.stringify([exits, turned])
    if (node.ports === now) return
    node.ports = now
    const before = Array.from(node.element.querySelectorAll<HTMLElement>(".port"))
    const focused = before.find((old) => old === document.activeElement)?.dataset.exit
    for (const old of before) old.remove()
    for (const { exit, free } of exits) {
      const side = exit.when && ((exit.when === "yes") !== turned ? "upper" : "lower")
      const words = exit.when === "yes" ? "Yes" : exit.when === "no" ? "No" : "Next"
      const port = make("button", {
        type: "button",
        className: `port ${side ?? ""}`,
      })
      port.dataset.exit = exit.when ?? "next"
      if (exit.when && free) port.dataset.words = words
      port.addEventListener("pointerdown", (event) => pull(event, exit))
      port.addEventListener("click", (event) => {
        if (event.detail !== 0) return
        const { x, y } = placeOf(exit.from)
        const at = onWorld({ x: x + 265, y })
        pulling = { exit, at }
        wake()
        parts.pulled(exit, at, true)
      })
      node.element.append(port)
      if (port.dataset.exit === focused) port.focus({ preventScroll: true })
    }
  }

  const setNodes = () => {
    if (!view) return
    const { form, run, mode, starts } = view
    for (const [stepId, { element }] of drawn) {
      if (stepOf(form, stepId)) continue
      element.remove()
      drawn.delete(stepId)
    }
    for (const step of form.steps) {
      let node = drawn.get(step.stepId)
      if (node && !node.element.classList.contains(step.kind)) {
        node.element.remove()
        node = undefined
      }
      if (!node) {
        node = makeNode(step)
        drawn.set(step.stepId, node)
      }
      const seen = mode === "watch" ? seenStep(run, step.stepId) : undefined
      const { element, picture, name, note } = node
      const itself =
        step.kind === "start" && starts ? startsMark(starts, here()) : undefined
      if (writing !== step.stepId) name.textContent = itself?.name ?? label(step)
      if (step.kind === "start" && element.classList.contains("timed") !== !!itself) {
        element.classList.toggle("timed", itself !== undefined)
        picture.replaceChildren(icon(itself === undefined ? "start" : "clock"))
      }
      note.textContent = itself?.note ?? stepNote(step, seen)
      element.dataset.standing = mode === "watch" ? (seen?.standing ?? "none") : "none"
      element.classList.toggle("away", hidden === step.stepId)
      element.style.setProperty("--c", paint(placeOf(step.stepId).x))
      setPlace(element, onWorld(placeOf(step.stepId)))
      setPorts(node, step)
      element.setAttribute(
        "aria-label",
        spoken(step, seen, starts && itself && startsWords(starts, here())),
      )
      for (const port of Array.from(
        element.querySelectorAll<HTMLElement>("[data-exit]"),
      )) {
        const { exit } = port.dataset
        const after = exit === "next" ? "" : `, if ${exit ?? ""}`
        port.setAttribute(
          "aria-label",
          `After ${label(step)}${after}: choose what happens`,
        )
      }
    }
    for (const node of drawn.values())
      node.half = [node.element.offsetWidth / 2, node.element.offsetHeight / 2]
  }

  const setTies = () => {
    if (!view) return
    const { form } = view
    const now = new Set(form.links.map(linkKey))
    for (const [key, { add, says }] of tied) {
      if (now.has(key)) continue
      add.remove()
      says?.remove()
      tied.delete(key)
    }
    for (const link of form.links) {
      const key = linkKey(link)
      if (!tied.has(key)) {
        const add = iconButton(
          "plus",
          "Add a step on this line",
          () => {
            if (panned) return
            const current = view?.form.links.find((each) => linkKey(each) === key)
            if (current) parts.insert(current, pointOn(lineOf(current), 0.5))
          },
          "add",
        )
        const says =
          link.when &&
          make("span", { className: "way" }, link.when === "yes" ? "Yes" : "No")
        if (says) world.append(says)
        world.prepend(add)
        tied.set(key, { add, says: says || undefined })
      }
      tied
        .get(key)
        ?.add.setAttribute(
          "aria-label",
          `Add a step between ${nameOf(link.from)} and ${nameOf(link.to)}`,
        )
      tied.get(key)?.says?.style.setProperty("--c", paint(placeOf(link.from).x + 50))
    }
  }

  const measure = () => {
    if (flow.clientWidth === width && flow.clientHeight === height) return
    const isNew = width === 0 || width < NARROW !== flow.clientWidth < NARROW
    const isWider = width !== flow.clientWidth
    const down = flow.offsetTop - top
    top = flow.offsetTop
    width = flow.clientWidth
    height = flow.clientHeight
    const dense = Math.min(window.devicePixelRatio || 1, 2)
    canvas.width = width * dense
    canvas.height = height * dense
    downwards = width < NARROW
    flow.classList.toggle("downwards", downwards)
    setNodes()
    if (isNew) begin()
    else if (isWider) home?.()
    else {
      camera = { ...camera, y: camera.y - down }
      if (aim) aim = { ...aim, y: aim.y - down }
    }
    showNow(last)
  }

  const begin = () => {
    seeAll(FIRST_SMALLEST)
    home = begin
  }

  const seeWhole = () => {
    seeAll()
    home = seeWhole
  }

  const fingers = new Map<number, Point>()
  let from: Point = [0, 0]
  let panned = false
  let apart = 0
  flow.addEventListener("pointerdown", (event) => {
    if ((event.target as Element).closest(".pop, .script-panel, .zoom")) return
    if (event.button !== 0) return
    parts.background()
    from = [event.clientX, event.clientY]
    panned = false
    fingers.set(event.pointerId, [event.clientX, event.clientY])
    apart = 0
    aim = undefined
    flow.classList.add("panning")
  })
  window.addEventListener("pointermove", (event) => {
    const was = fingers.get(event.pointerId)
    if (!was) return
    fingers.set(event.pointerId, [event.clientX, event.clientY])
    if (Math.hypot(event.clientX - from[0], event.clientY - from[1]) > 5) panned = true
    if (fingers.size === 1) {
      const by: Point = [event.clientX - was[0], event.clientY - was[1]]
      camera = { ...camera, x: camera.x + by[0], y: camera.y + by[1] }
      if (by[0] !== 0 || by[1] !== 0) {
        follows = false
        home = undefined
      }
      wake()
      return
    }
    const [a, b] = [...fingers.values()]
    if (!a || !b) return
    const now = Math.hypot(a[0] - b[0], a[1] - b[1])
    const [clientX, clientY] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]
    if (apart > 0) zoomBy(now / apart, inFlow({ clientX, clientY }), true)
    apart = now
  })
  const lift = (event: PointerEvent) => {
    fingers.delete(event.pointerId)
    apart = 0
    if (fingers.size > 0) return
    flow.classList.remove("panning")
    setTimeout(() => {
      panned = false
    })
  }
  window.addEventListener("pointerup", lift)
  window.addEventListener("pointercancel", lift)
  flow.addEventListener(
    "wheel",
    (event) => {
      if ((event.target as Element).closest(".pop, .script-panel")) return
      event.preventDefault()
      if (event.ctrlKey || event.metaKey) {
        zoomBy(Math.exp(-event.deltaY * 0.008), inFlow(event), true)
        return
      }
      follows = false
      home = undefined
      aim = undefined
      camera = { ...camera, x: camera.x - event.deltaX, y: camera.y - event.deltaY }
      wake()
    },
    { passive: false },
  )
  new ResizeObserver(measure).observe(flow)

  return {
    show(next: StageView) {
      const before = view
      view = next
      placed = places(next.form)
      const across = [...placed.values()].map(({ x }) => x)
      span = [Math.min(...across), Math.max(900, ...across)]
      const other = before?.workflowId !== next.workflowId
      const otherRun = before?.run?.runId !== next.run?.runId
      if (other || otherRun || next.mode === "build")
        lit = isGoing(next.run) ? new Map() : allLit(next.form, next.run)
      if (other) endWriting?.()
      setNodes()
      setTies()
      measure()
      if (other || before?.mode !== next.mode) {
        follows = true
        begin()
      }
      wake()
    },
    seeAll() {
      follows = false
      seeWhole()
    },
    isFollowing: () => follows,
    startFollowing() {
      follows = true
    },
    follow(stepIds: readonly string[]) {
      follows = true
      lookAt(stepIds)
    },
    stopWriting: () => endWriting?.(),
    lookAt(stepIds: readonly string[]) {
      follows = false
      lookAt(stepIds)
    },
    followTo(stepIds: readonly string[]) {
      if (follows) lookAt(stepIds)
    },
    zoomBy,
    makeRoom(on: number) {
      left = on
      seeWhole()
    },
    letGo() {
      pulling = undefined
      wake()
    },
    hide(stepId: string | undefined) {
      hidden = stepId
      for (const [each, { element }] of drawn)
        element.classList.toggle("away", each === stepId)
    },
    poke(stepId: string, exit?: "yes" | "no") {
      const node = drawn.get(stepId)?.element
      const target = exit ? node?.querySelector(`[data-exit="${exit}"]`) : node
      target?.animate([{ scale: 1 }, { scale: exit ? 1.8 : 1.06 }, { scale: 1 }], {
        duration: parts.still() ? 0 : 280,
        iterations: 2,
      })
    },
    colour: (stepId: string) => paint(placeOf(stepId).x),
    spot(at: string | Point): Point {
      const [x, y] = typeof at === "string" ? onWorld(placeOf(at)) : at
      return [x * camera.scale + camera.x, y * camera.scale + camera.y]
    },
    size: (): Point => [width, height],
    holdStep,
    write(
      stepId: string,
      {
        text,
        typed,
        typedAll,
        remove,
      }: {
        readonly text: string
        readonly typed: (text: string) => void
        readonly typedAll: () => void
        readonly remove: () => void
      },
    ) {
      const node = drawn.get(stepId)
      if (!node || writing === stepId) return
      endWriting?.()
      writing = stepId
      const says = make("textarea", {
        className: "says",
        rows: 1,
        value: text,
        maxLength: 400,
        placeholder: "the customer is upset",
        label: "If this is true",
      })
      const cross = iconButton(
        "close",
        "Remove this step",
        () => {
          end()
          remove()
        },
        "remove",
      )
      const grow = () => {
        node.name.textContent = `${says.value || says.placeholder}\u200b`
        node.half = [node.element.offsetWidth / 2, node.element.offsetHeight / 2]
        wake()
      }
      const end = () => {
        if (writing !== stepId) return
        writing = undefined
        endWriting = undefined
        node.element.removeEventListener("focusout", left)
        says.remove()
        cross.remove()
        typedAll()
        node.element.classList.remove("writing")
        setNodes()
        wake()
      }
      const left = (event: FocusEvent) => {
        if (!node.element.contains(event.relatedTarget as Node | null)) end()
      }
      endWriting = end
      cross.addEventListener("pointerdown", (event) => {
        event.stopPropagation()
        event.preventDefault()
      })
      says.addEventListener("pointerdown", (event) => event.stopPropagation())
      says.addEventListener("input", () => {
        typed(says.value.replace(/\n/g, " "))
        grow()
      })
      says.addEventListener("keydown", (event) => {
        event.stopPropagation()
        if (event.isComposing || (event.key !== "Enter" && event.key !== "Escape")) return
        event.preventDefault()
        end()
        node.element.focus({ preventScroll: true })
      })
      node.element.addEventListener("focusout", left)
      node.element.classList.add("writing")
      node.element.querySelector(".words")?.append(says)
      node.element.querySelector(".words")?.after(cross)
      grow()
      says.focus({ preventScroll: true })
      says.setSelectionRange(says.value.length, says.value.length)
    },
    repaint() {
      setNodes()
      setTies()
      wake()
    },
    isChoice: (stepId: string) => {
      const step = view && stepOf(view.form, stepId)
      return step ? chooses(step) : false
    },
  }
}
