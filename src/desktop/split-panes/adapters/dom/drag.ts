import { useEffect, type RefObject } from "react"
import type { SplitPanesSource } from "../../application/ports"
import {
  copyShape,
  idle,
  keyToDrag,
  ownsDragResources,
  sameAim,
  stepDrag,
  type DragEvent,
  type DragPhase,
  type Size,
} from "../../model/drag"
import {
  dropOutcome,
  refusedZones,
  restAfter,
  type Aim,
  type Carried,
  type DropOutcome,
  type PointerSample,
  type Targets,
} from "../../model/drop"
import type { PaneKey, PaneLayout, Zone } from "../../model/pane-layout"
import { paneBox, placements, type PaneRoom } from "../../model/pane-sizing"
import { durationToken, motionToken } from "../../../adapters/motion"
import { classes, gridOf, marks, reflectMark } from "./marks"

const dragPreview = "split-panes-preview"

const previews = new WeakMap<Element, Set<Animation>>()

const cornered = new WeakMap<Element, Set<HTMLElement>>()

const steppedAside = (pane: HTMLElement) => {
  const corner = pane.getAttribute(marks.dragCorner)
  return corner === "yes" || (corner !== "no" && pane.hasAttribute(marks.corner))
}

function markCorner(root: Element, pane: HTMLElement, corner: boolean | null) {
  const held = cornered.get(root) ?? new Set<HTMLElement>()
  cornered.set(root, held)
  const differs = corner !== null && corner !== pane.hasAttribute(marks.corner)
  if (differs) held.add(pane)
  else held.delete(pane)
  const value = differs ? (corner ? "yes" : "no") : null
  if (pane.getAttribute(marks.dragCorner) === value) return
  if (value) pane.setAttribute(marks.dragCorner, value)
  else pane.removeAttribute(marks.dragCorner)
}

function track(root: Element, animation: Animation): Animation {
  const held = previews.get(root) ?? new Set<Animation>()
  previews.set(root, held)
  held.add(animation)
  void animation.finished.catch(() => undefined)
  return animation
}

function effectElement(effect: AnimationEffect | null | undefined): HTMLElement | null {
  if (typeof effect !== "object" || effect === null) return null
  if (!("target" in effect)) return null
  const target = effect.target
  return target instanceof HTMLElement ? target : null
}

interface Drawn {
  readonly dx: number
  readonly dy: number
  readonly sx: number
  readonly sy: number
  readonly opacity: number
}

const transformOf = ({ dx, dy, sx, sy }: Drawn) =>
  `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`

const shapeSteps = 12

const lerp = (a: number, b: number, progress: number) => a + (b - a) * progress

const sameSize = (a: Size, b: Size) =>
  Math.abs(a.width - b.width) < 0.5 && Math.abs(a.height - b.height) < 0.5

function readyWasCancelled(error: unknown): boolean {
  return (
    typeof error === "object" &&
    error !== null &&
    "name" in error &&
    (error as { name?: unknown }).name === "AbortError"
  )
}

function together(animations: readonly Animation[]) {
  const now = document.timeline?.currentTime
  if (now === null || now === undefined) return
  for (const animation of animations) animation.startTime = now
  const pending = animations.filter(
    (animation) => typeof animation.ready?.then === "function",
  )
  if (pending.length === 0) return
  void Promise.all(
    pending.map((animation) =>
      animation.ready.then(
        () => {
          if (animation.playState !== "running") return
          if (animation.startTime !== now) animation.startTime = now
        },
        (error: unknown) => {
          if (readyWasCancelled(error)) return
          throw error
        },
      ),
    ),
  ).catch((error: unknown) => {
    const reported = error instanceof Error ? error : new Error(String(error))
    if (typeof reportError === "function") reportError(reported)
    else console.error(reported)
  })
}

const progressOf = (animation: Animation | null) => {
  const progress = animation?.effect?.getComputedTiming().progress
  return progress === null || progress === undefined ? 1 : progress
}

export function letGoOfDragPreview(root: Element): void {
  cornered.get(root)?.forEach((pane) => markCorner(root, pane, null))
  cornered.delete(root)
  const held = previews.get(root)
  if (!held) return
  held.forEach((animation) => animation.cancel())
  previews.delete(root)
}

const placementStamp = (columns: PaneLayout["columns"] | null): string => {
  if (!columns) return ""
  return placements(columns)
    .panes.map((pane) =>
      [
        pane.key,
        pane.x,
        pane.width,
        pane.column,
        pane.columns,
        pane.y,
        pane.height,
        pane.row,
        pane.rows,
      ].join(","),
    )
    .sort()
    .join("|")
}

const paintedStamp = (root: ParentNode): string | null => {
  const panes = [...root.querySelectorAll<HTMLElement>("[data-pane-key]")].filter(
    (pane) => !pane.closest(`.${classes.ghost}, .${classes.layer}`),
  )
  if (!panes.some((pane) => pane.style.getPropertyValue("--cx") !== "")) return null
  return panes
    .map((pane) =>
      [
        pane.getAttribute("data-pane-key"),
        pane.style.getPropertyValue("--cx"),
        pane.style.getPropertyValue("--cw"),
        pane.style.getPropertyValue("--ci"),
        pane.style.getPropertyValue("--cn"),
        pane.style.getPropertyValue("--ry"),
        pane.style.getPropertyValue("--rh"),
        pane.style.getPropertyValue("--ri"),
        pane.style.getPropertyValue("--rn"),
      ].join(","),
    )
    .sort()
    .join("|")
}

interface Box {
  readonly left: number
  readonly top: number
  readonly width: number
  readonly height: number
}

const boxOf = (rect: DOMRect | Box): Box => ({
  left: rect.left,
  top: rect.top,
  width: rect.width,
  height: rect.height,
})

function settledBox(column: Element): Box {
  const rect = column.getBoundingClientRect()
  const transform = getComputedStyle(column).transform
  const values = /^matrix(3d)?\(([^)]*)\)$/.exec(transform)
  if (!values) return boxOf(rect)
  const numbers = (values[2] ?? "").split(",").map(Number)
  const [dx, dy] = values[1] ? [numbers[12], numbers[13]] : [numbers[4], numbers[5]]
  return {
    left: rect.left - (dx ?? 0),
    top: rect.top - (dy ?? 0),
    width: rect.width,
    height: rect.height,
  }
}

function boxes(layout: PaneLayout, grid: Box): Map<PaneKey, Box> {
  return new Map(
    placements(layout.columns).panes.map((placement) => [
      placement.key,
      paneBox(placement, grid),
    ]),
  )
}

function between(from: Box, to: Box, opacity = 1): Drawn {
  return {
    dx: to.left + to.width / 2 - (from.left + from.width / 2),
    dy: to.top + to.height / 2 - (from.top + from.height / 2),
    sx: to.width / from.width,
    sy: to.height / from.height,
    opacity,
  }
}

const landingGrid = (grid: Box, spare: number): Box => ({
  ...grid,
  left: grid.left - spare,
  width: grid.width + spare,
})

const inside = (box: Box, grid: Box): Box => {
  const left = Math.max(box.left, grid.left)
  const top = Math.max(box.top, grid.top)
  return {
    left,
    top,
    width: Math.min(box.left + box.width, grid.left + grid.width) - left,
    height: Math.min(box.top + box.height, grid.top + grid.height) - top,
  }
}

export function saying(outcome: DropOutcome, zone: Zone, title: string): string {
  const where = zone === "top" ? "above" : zone === "bottom" ? "below" : `${zone} of`
  switch (outcome.does) {
    case "swap":
      return `Swap with ${title}`
    case "move":
      return `Move ${where} ${title}`
    case "replace":
      return `Open in place of ${title}`
    case "split":
      return `Split ${where} ${title}`
    case "go-to":
      return `Go to ${title}`
  }
}

interface Made {
  readonly layer: HTMLElement
  readonly carrier: HTMLElement
  readonly glider: HTMLElement
  readonly ghost: HTMLElement
  readonly inner: HTMLElement
  readonly pressed: HTMLElement
  readonly shield: HTMLElement
  readonly home: Box
  readonly grab: { x: number; y: number }
  readonly size: Size
  readonly grid: Box
  readonly room: PaneRoom | undefined
  readonly targets: Targets | null
  readonly clearTop: number
  readonly parts: ReadonlyMap<HTMLElement, readonly PanePart[]>
  readonly motion: { duration: number; easing: string }
  readonly drawing: {
    pointer: { x: number; y: number }
    glide: Animation | null
    fade: Animation | null
    laid: Size
    shape: { from: Size; to: Size; motion: Animation | null; counter: Animation | null }
    frame: number
    still: number
    shown: Aim | null
    outcome: DropOutcome | null
    outline: HTMLElement | null
    landing: Box | null
  }
}

interface PanePart {
  readonly element: HTMLElement
  readonly left: number
  readonly top: number
  readonly keeps: "top-left" | "top" | "foot" | "middle"
}

const keepings = ["top-left", "foot", "middle"] as const

const isMark = (value: string | undefined): value is (typeof keepings)[number] =>
  keepings.some((keeping) => keeping === value)

function keepsOf(element: HTMLElement): PanePart["keeps"] {
  const marked = element.getAttribute(marks.keeps) ?? undefined
  return isMark(marked) ? marked : "top"
}

function partsOf(pane: HTMLElement): PanePart[] {
  const offset = (element: HTMLElement) => {
    let left = 0
    let top = 0
    for (
      let at: HTMLElement | null = element;
      at && at !== pane;
      at = at.offsetParent as HTMLElement | null
    ) {
      left += at.offsetLeft
      top += at.offsetTop
    }
    return { left, top }
  }
  const part = (element: HTMLElement): PanePart => {
    const { left, top } = offset(element)
    return {
      element,
      left,
      top,
      keeps: keepsOf(element),
    }
  }
  const within = (element: Element): HTMLElement[] =>
    Array.from(element.children, (child) =>
      child.hasAttribute(marks.through) ? within(child) : [child as HTMLElement],
    ).flat()
  return within(pane).map(part)
}

export interface SplitPanesDragOptions {
  readonly copyOf: (
    carried: Carried,
    context: {
      readonly pressed: HTMLElement
      readonly pane: HTMLElement | null
      readonly picture: (element: Element) => HTMLElement
      readonly focusedPane: HTMLElement | null
    },
  ) => HTMLElement
  readonly copySize: Size | null
  readonly previewPanes: boolean
  readonly covered: (root: HTMLElement) => readonly Element[]
  readonly stripped?: readonly string[]
  readonly dropped?: readonly string[]
  readonly unscaled?: readonly string[]
  readonly clearOf?: (root: HTMLElement) => HTMLElement | null
}

const alwaysStripped = [
  "id",
  "tabindex",
  "aria-label",
  "aria-labelledby",
  "aria-describedby",
  "data-pane-key",
  "data-flip",
  "data-flip-id",
  marks.dragPane,
  marks.dragItem,
  marks.carrying,
  marks.lifted,
  marks.waiting,
  marks.flying,
  marks.measuring,
  marks.card,
]

export function useSplitPanesDrag(
  root: RefObject<HTMLElement | null>,
  source: SplitPanesSource,
  options: SplitPanesDragOptions,
): void {
  useEffect(() => {
    const scope = root.current
    if (!scope) return

    const announcer = document.createElement("div")
    announcer.className = classes.announcer
    announcer.setAttribute("role", "status")
    announcer.setAttribute("aria-live", "polite")
    scope.append(announcer)

    let phase: DragPhase<Made> = idle
    const carried = () => (phase.kind === "carrying" ? phase.made : null)

    let waiting: { frame: number; timer: number } | null = null
    let active = true
    let glassFrame: number | null = null
    let glass = 0
    const holdGlass = (on: boolean) => {
      if (!active) return
      if (glassFrame !== null) cancelAnimationFrame(glassFrame)
      glassFrame = null
      const generation = ++glass
      if (on) {
        reflectMark(scope, marks.pressing, options.previewPanes)
        reflectMark(scope, marks.blur, false)
        return
      }
      if (!options.previewPanes) return
      glassFrame = requestAnimationFrame(() => {
        glassFrame = requestAnimationFrame(() => {
          glassFrame = requestAnimationFrame(() => {
            if (!active || generation !== glass) return
            reflectMark(scope, marks.pressing, false)
            reflectMark(scope, marks.blur, true)
            glassFrame = requestAnimationFrame(() => {
              if (!active || generation !== glass) return
              glassFrame = null
              reflectMark(scope, marks.blur, false)
            })
          })
        })
      })
    }
    let releaseDrop: (() => void) | null = null
    let heldUnmark: (() => void) | null = null
    let endPreview: (() => void) | null = null
    let keepPanePreview = false

    const releaseReflow = () => reflectMark(scope, marks.reflow, false)

    let seen: { columns: unknown; watched: readonly unknown[] } = {
      columns: null,
      watched: [],
    }

    const layoutNow = () => source.layout()
    const paneElement = (key: PaneKey) =>
      scope.querySelector<HTMLElement>(`[data-pane-key="${key}"]`)

    const previewed = new Map<
      HTMLElement,
      {
        from: Box
        to: Box
        opacity: { from: number; to: number }
        motion: Animation
        parts: Animation[]
      }
    >()
    const drawnNow = (pane: HTMLElement, real: Box) => {
      const held = previewed.get(pane)
      if (!held) return { box: real, opacity: 1 }
      const progress = progressOf(held.motion)
      return {
        box: {
          left: lerp(held.from.left, held.to.left, progress),
          top: lerp(held.from.top, held.to.top, progress),
          width: held.to.width,
          height: held.to.height,
        },
        opacity: lerp(held.opacity.from, held.opacity.to, progress),
      }
    }
    const letGo = (pane: HTMLElement) => {
      const held = previewed.get(pane)
      if (!held) return
      previewed.delete(pane)
      markCorner(scope, pane, null)
      if (pane.style.clipPath) pane.style.clipPath = ""
      for (const animation of [held.motion, ...held.parts]) {
        const target = effectElement(animation.effect)
        if (target?.style.clipPath) target.style.clipPath = ""
        animation.cancel()
        previews.get(scope)?.delete(animation)
      }
    }

    const reflow = (
      made: Made,
      pane: HTMLElement,
      real: Box,
      to: Box | null,
      fade = false,
      corner = false,
    ) => {
      const from = drawnNow(pane, real)
      const target = to ?? real
      const opacity = { from: from.opacity, to: to && fade ? 0.2 : 1 }
      const resting = to ? corner : pane.hasAttribute(marks.corner)
      const leaving = steppedAside(pane) && !resting
      letGo(pane)
      markCorner(scope, pane, resting || leaving)
      const parts = made.parts.get(pane) ?? []
      const docked = parts.some(({ keeps }) => keeps === "foot")
      const box: Keyframe[] = []
      const counter: Keyframe[] = []
      for (let step = 0; step <= shapeSteps; step++) {
        const progress = step / shapeSteps
        const placed = {
          left: lerp(from.box.left, target.left, progress),
          top: lerp(from.box.top, target.top, progress),
          width: target.width,
          height: target.height,
        }
        const drawing = between(real, placed, lerp(opacity.from, opacity.to, progress))
        const frame: Keyframe = { transform: transformOf(drawing) }
        if (opacity.from !== 1 || opacity.to !== 1) frame.opacity = drawing.opacity
        box.push(frame)
        counter.push({ transform: `scale(${1 / drawing.sx}, ${1 / drawing.sy})` })
      }
      pane.style.transformOrigin = "50% 50%"
      const motion = track(
        scope,
        pane.animate(box, { ...made.motion, fill: "forwards", id: dragPreview }),
      )
      const shrinks = target.width < real.width
      const clip =
        docked && target.height < real.height - 0.5
          ? `inset(0 0 ${real.height - target.height}px 0)`
          : ""
      const unscaled = options.unscaled ?? []
      const undone = parts.flatMap(({ element, left, top, keeps }) => {
        if (unscaled.some((selector) => element.matches(selector))) return []
        const across =
          keeps === "top-left" || (keeps !== "middle" && shrinks) ? 0 : real.width / 2
        const down =
          keeps === "foot" ? real.height : keeps === "middle" ? real.height / 2 : 0
        element.style.transformOrigin = `${across - left}px ${down - top}px`
        element.style.clipPath = keeps === "top" ? clip : ""
        return track(
          scope,
          element.animate(counter, {
            ...made.motion,
            fill: "forwards",
            id: dragPreview,
          }),
        )
      })
      together([motion, ...undone])
      previewed.set(pane, { from: from.box, to: target, opacity, motion, parts: undone })
      if (leaving)
        void motion.finished
          .then(() => {
            if (previewed.get(pane)?.motion === motion) markCorner(scope, pane, resting)
          })
          .catch(() => undefined)
    }

    const placeholder = (made: Made, landingBox: Box | null) => {
      let box = landingBox
      const { drawing } = made
      if (!box) {
        drawing.landing = null
        drawing.outline?.remove()
        drawing.outline = null
        return
      }
      if (box.top < made.clearTop) {
        const cut = made.clearTop - box.top
        box = { ...box, top: made.clearTop, height: Math.max(0, box.height - cut) }
      }
      drawing.landing = box
      const fresh = !drawing.outline
      const element = drawing.outline ?? document.createElement("div")
      element.className = classes.placeholder
      Object.assign(element.style, {
        transform: `translate(${box.left}px, ${box.top}px)`,
        width: `${box.width}px`,
        height: `${box.height}px`,
      })
      if (fresh) scope.append(element)
      drawing.outline = element
    }

    const preview = (made: Made, outcome: DropOutcome | null, aim: Aim | null) => {
      const layout = layoutNow()
      if (!layout) return
      const { grid, room } = made
      const real = boxes(layout, grid)
      if (!options.previewPanes) {
        const target = aim ? real.get(aim.target) : null
        const box = target && outcome ? inside(target, grid) : null
        if (box && aim) {
          const horizontal = aim.zone === "left" || aim.zone === "right"
          const vertical = aim.zone === "top" || aim.zone === "bottom"
          placeholder(made, {
            left: box.left + (aim.zone === "right" ? box.width / 2 : 0),
            top: box.top + (aim.zone === "bottom" ? box.height / 2 : 0),
            width: horizontal ? box.width / 2 : box.width,
            height: vertical ? box.height / 2 : box.height,
          })
        } else placeholder(made, null)
        announcer.textContent =
          outcome && aim
            ? saying(
                outcome,
                aim.zone,
                paneElement(aim.target)?.getAttribute("aria-label") ?? "the pane",
              )
            : ""
        return
      }
      const spare = outcome?.takesSpare ? (room?.spare ?? 0) : 0
      const landing = outcome ? boxes(outcome.layout, landingGrid(grid, spare)) : null
      const corners = new Set(
        outcome
          ? placements(outcome.layout.columns).panes.flatMap((placement) =>
              placement.corner ? [placement.key] : [],
            )
          : [],
      )
      if (scope.hasAttribute(marks.takesSpare) !== Boolean(outcome?.takesSpare))
        scope.toggleAttribute(marks.takesSpare, Boolean(outcome?.takesSpare))
      if (outcome && landing && !scope.hasAttribute(marks.reflow))
        reflectMark(scope, marks.reflow, true)
      for (const [key, box] of real) {
        const pane = paneElement(key)
        if (!pane) continue
        const to = landing?.get(key) ?? null
        const replaced = outcome?.does === "replace" && key === outcome.lands
        reflow(
          made,
          pane,
          box,
          outcome && to ? inside(to, landingGrid(grid, spare)) : null,
          replaced,
          corners.has(key),
        )
      }
      const lands = outcome && landing ? (landing.get(outcome.lands) ?? null) : null
      placeholder(made, lands && inside(lands, landingGrid(grid, spare)))
      announcer.textContent =
        outcome && aim
          ? saying(
              outcome,
              aim.zone,
              paneElement(aim.target)?.getAttribute("aria-label") ?? "the pane",
            )
          : ""
    }

    const show = () => {
      if (phase.kind !== "carrying") return
      const { aim, carried: what, made } = phase
      const { drawing } = made
      drawing.frame = 0
      if (sameAim(aim, drawing.shown)) return
      drawing.shown = aim
      const layout = layoutNow()
      const outcome =
        aim && layout ? dropOutcome(layout, what, aim.target, aim.zone, made.room) : null
      if (outcome === drawing.outcome) return
      drawing.outcome = outcome
      preview(made, outcome, aim)
      const shape = options.copySize ?? copyShape(made.size, drawing.landing)
      if (!sameSize(shape, drawing.shape.to)) reshape(made, shape)
    }

    const glideNow = ({ grab, size, drawing }: Made) => {
      const rest = 1 - progressOf(drawing.glide)
      return {
        x: (size.width / 2 - grab.x) * rest,
        y: (size.height / 2 - grab.y) * rest,
      }
    }

    const reshape = (
      made: Made,
      size: Size,
      by: { x: number; y: number } = { x: 0, y: 0 },
      opacity?: { from: number; to: number },
    ): Animation => {
      const { ghost, inner, drawing } = made
      drawing.shape.motion?.cancel()
      drawing.shape.counter?.cancel()
      if (!sameSize(size, drawing.laid)) {
        ghost.style.width = `${size.width}px`
        ghost.style.height = `${size.height}px`
        drawing.laid = size
      }
      const box: Keyframe[] = []
      const counter: Keyframe[] = []
      for (let step = 0; step <= shapeSteps; step++) {
        const progress = step / shapeSteps
        box.push({
          transform: `translate(${by.x * progress - size.width / 2}px, ${by.y * progress - size.height / 2}px) scale(1, 1)`,
          ...(opacity ? { opacity: lerp(opacity.from, opacity.to, progress) } : {}),
        })
        counter.push({ transform: "scale(1, 1)" })
      }
      const options: KeyframeAnimationOptions = { ...made.motion, fill: "forwards" }
      const motion = ghost.animate(box, options)
      const undone = inner.animate(counter, options)
      together([motion, undone])
      drawing.shape = { from: drawing.shape.to, to: size, motion, counter: undone }
      return motion
    }

    const flyTo = (made: Made, box: Box, fade: boolean) => {
      const { glider, drawing } = made
      const glide = glideNow(made)
      drawing.glide?.cancel()
      drawing.glide = null
      glider.style.transform = `translate(${glide.x}px, ${glide.y}px)`
      const by = {
        x: box.left + box.width / 2 - drawing.pointer.x - glide.x,
        y: box.top + box.height / 2 - drawing.pointer.y - glide.y,
      }
      return reshape(made, options.copySize ?? box, by, { from: 1, to: fade ? 0 : 1 })
    }

    const ghostFor = (
      carried: Carried,
      pressed: HTMLElement,
      size: { width: number; height: number },
    ) => {
      const ghost = document.createElement("div")
      ghost.className = classes.ghost
      ghost.setAttribute("aria-hidden", "true")
      // eslint-disable-next-line nessa/one-surface -- a picture made here, not a region a cover hides
      ghost.inert = true
      Object.assign(ghost.style, {
        width: `${size.width}px`,
        height: `${size.height}px`,
        transform: `translate(${-size.width / 2}px, ${-size.height / 2}px)`,
      })
      const inner = document.createElement("div")
      inner.className = "split-panes-ghost-inner"
      ghost.append(inner)
      const stripped = [...alwaysStripped, ...(options.stripped ?? [])]
      const picture = (
        element: Element,
        prune?: (from: Element, copy: Element) => void,
      ): HTMLElement => {
        const clone = element.cloneNode(false) as HTMLElement
        const omit = options.dropped ?? []
        for (const child of element.childNodes) {
          if (
            child instanceof Element &&
            omit.some((selector) => child.matches(selector))
          )
            continue
          clone.append(child.cloneNode(true))
        }
        prune?.(element, clone)
        for (const node of [clone, ...clone.querySelectorAll<HTMLElement>("*")]) {
          for (const name of stripped) node.removeAttribute(name)
        }
        return clone
      }
      const onScreenOnly = (from: Element, to: Element) => {
        const scroller = from.querySelector<HTMLElement>(`[${marks.scroll}]`)
        const content = scroller?.firstElementChild
        const copied = to.querySelector<HTMLElement>(`[${marks.scroll}] > :first-child`)
        if (!scroller || !content || !copied) return
        const view = scroller.getBoundingClientRect()
        const parts = Array.from(content.children, (child) =>
          child.getBoundingClientRect(),
        )
        const copies = Array.from(copied.children)
        const firstShown = parts.findIndex((part) => part.bottom > view.top)
        if (firstShown >= 0) {
          parts.forEach((part, index) => {
            if (index < firstShown || part.top >= view.bottom) copies[index]?.remove()
          })
          if (firstShown > 0) {
            const spacer = document.createElement("div")
            spacer.style.height = `${parts[firstShown].top - parts[0].top}px`
            copied.prepend(spacer)
          }
        }
        if (scroller.scrollTop > 0)
          copied.style.transform = `translateY(${-scroller.scrollTop}px)`
      }
      const layout = layoutNow()
      const pane = carried.kind === "pane" ? paneElement(carried.pane) : null
      const copy = options.copyOf(carried, {
        pressed,
        pane,
        picture: (element) => picture(element, onScreenOnly),
        focusedPane: layout ? paneElement(layout.focused) : null,
      })
      copy.removeAttribute("style")
      copy.classList.add("split-panes-ghost-pane")
      inner.append(copy)
      return { ghost, inner }
    }

    const prepare = (
      carried: Carried,
      pressed: HTMLElement,
      x: number,
      y: number,
    ): Made | null => {
      const layout = layoutNow()
      const panes = gridOf(scope)
      const room = source.measure()
      if (!layout || !panes || !room) return null
      const rect = panes.getBoundingClientRect()
      const grid: Box = {
        left: rect.left,
        top: rect.top,
        width: room.width,
        height: room.height,
      }
      const from =
        carried.kind === "pane"
          ? paneElement(carried.pane)?.getBoundingClientRect()
          : paneElement(layout.focused)?.getBoundingClientRect()
      const size = options.copySize ?? {
        width: from?.width ?? 480,
        height: from?.height ?? 360,
      }
      const home: Box = options.copySize
        ? { left: x - size.width / 2, top: y - size.height / 2, ...size }
        : carried.kind === "pane" && from
          ? boxOf(from)
          : { left: x - size.width / 2, top: y - 20, ...size }
      const covered = options.covered(scope).map(settledBox)
      const parts = new Map(
        Array.from(
          options.previewPanes
            ? scope.querySelectorAll<HTMLElement>("[data-pane-key]")
            : [],
          (pane) => [pane, partsOf(pane)],
        ),
      )
      const motion = {
        duration: durationToken(scope, "--desktop-base"),
        easing: motionToken(scope, "--desktop-ease") ?? "ease",
      }
      const targets: Targets | null = source.targetable()
        ? {
            grid,
            panes: [...boxes(layout, grid)],
            covered,
            refused: refusedZones(layout, carried, room),
          }
        : null
      const { ghost, inner } = ghostFor(carried, pressed, size)
      const grab = { x: x - home.left, y: y - home.top }
      const layer = document.createElement("div")
      layer.className = classes.layer
      layer.setAttribute("aria-hidden", "true")
      const carrier = document.createElement("div")
      carrier.className = classes.carrier
      carrier.style.transform = `translate(${x}px, ${y}px)`
      const glider = document.createElement("div")
      glider.className = "split-panes-glider"
      glider.style.transform = `translate(${size.width / 2 - grab.x}px, ${size.height / 2 - grab.y}px)`
      ghost.setAttribute(marks.waiting, "")
      glider.append(ghost)
      carrier.append(glider)
      layer.append(carrier)
      scope.append(layer)
      const shield = document.createElement("div")
      shield.className = classes.shield
      shield.setAttribute("aria-hidden", "true")
      return {
        layer,
        carrier,
        glider,
        ghost,
        inner,
        pressed,
        shield,
        home,
        grab,
        size,
        grid,
        room,
        targets,
        clearTop: options.clearOf?.(scope)?.getBoundingClientRect().bottom ?? -Infinity,
        parts,
        motion,
        drawing: {
          pointer: { x, y },
          glide: null,
          fade: null,
          laid: size,
          shape: { from: size, to: size, motion: null, counter: null },
          frame: 0,
          still: 0,
          shown: null,
          outcome: null,
          outline: null,
          landing: null,
        },
      }
    }

    const begin = (made: Made, what: Carried, pointerId: number, at: PointerSample) => {
      const { carrier, glider, ghost, grab, size, shield, pressed, drawing } = made
      holdGlass(true)
      scope.toggleAttribute(marks.card, options.copySize !== null)
      drawing.pointer = { x: at.x, y: at.y }
      shield.addEventListener("lostpointercapture", onLost)
      window.getSelection()?.removeAllRanges()
      carrier.style.transform = `translate(${at.x}px, ${at.y}px)`
      ghost.removeAttribute(marks.waiting)
      drawing.glide = glider.animate(
        [
          {
            transform: `translate(${size.width / 2 - grab.x}px, ${size.height / 2 - grab.y}px)`,
          },
          { transform: "translate(0px, 0px)" },
        ],
        { ...made.motion, fill: "forwards" },
      )
      scope.append(shield)
      scope.setAttribute(marks.carrying, what.kind)
      pressed.setAttribute(marks.carrying, "")
      if (what.kind === "pane") paneElement(what.pane)?.setAttribute(marks.lifted, "")
      try {
        shield.setPointerCapture(pointerId)
      } catch (ignored) {
        void ignored
      }
      drawing.frame = requestAnimationFrame(() => {
        if (carried() === made) drawing.frame = requestAnimationFrame(show)
      })
      restLater(made, at.t)
    }

    const restLater = (made: Made, t: number) => {
      window.clearTimeout(made.drawing.still)
      made.drawing.still = window.setTimeout(
        () => send({ kind: "still", t: t + restAfter, targets: made.targets }),
        restAfter,
      )
    }

    const tidy = (made: Made, later: boolean | "held" = false) => {
      const { drawing, pressed, shield } = made
      cancelAnimationFrame(drawing.frame)
      window.clearTimeout(drawing.still)
      shield.remove()
      window.getSelection()?.removeAllRanges()
      const { outline } = drawing
      const unmark = () => {
        outline?.remove()
        scope.removeAttribute(marks.carrying)
        scope.removeAttribute(marks.card)
        pressed.removeAttribute(marks.carrying)
        scope
          .querySelectorAll(`[${marks.lifted}]`)
          .forEach((pane) => pane.removeAttribute(marks.lifted))
        releaseReflow()
        holdGlass(false)
        announcer.textContent = ""
      }
      if (later === "held") {
        heldUnmark = () => {
          if (ownsDragResources(phase, made)) unmark()
        }
        return
      }
      if (later)
        requestAnimationFrame(() =>
          requestAnimationFrame(() => {
            if (ownsDragResources(phase, made)) unmark()
          }),
        )
      else unmark()
    }

    const releasePreview = () => {
      ;[...previewed.keys()].forEach(letGo)
      letGoOfDragPreview(scope)
      previewed.clear()
    }

    const releaseMade = (made: Made) => {
      made.drawing.fade?.cancel()
      made.drawing.glide?.cancel()
      made.drawing.shape.motion?.cancel()
      made.drawing.shape.counter?.cancel()
      if (!keepPanePreview) {
        releasePreview()
        scope.removeAttribute(marks.takesSpare)
      }
      tidy(made)
      made.layer.remove()
    }

    const landed = (made: Made) => {
      if (!ownsDragResources(phase, made)) return
      releaseMade(made)
      send({ kind: "landed", made })
    }

    const cancel = (made: Made, how: "home" | "at-once") => {
      if (how === "at-once") {
        landed(made)
        return
      }
      preview(made, null, null)
      const back = flyTo(made, made.home, true)
      scope.removeAttribute(marks.takesSpare)
      tidy(made, true)
      void back.finished
        .catch(() => undefined)
        .then(() => {
          if (!ownsDragResources(phase, made)) return
          releaseReflow()
          landed(made)
        })
    }

    const drop = (made: Made, what: Carried, aim: Aim) => {
      const { ghost, room, drawing } = made
      const flight = drawing.landing ? flyTo(made, drawing.landing, false) : null
      tidy(made, "held")
      const proposalHolds = () => {
        const watched = source.watched()
        if (
          layoutNow()?.columns !== seen.columns ||
          watched.length !== seen.watched.length ||
          watched.some((value, index) => value !== seen.watched[index])
        )
          return false
        return what.kind !== "item" || source.holds(what.item)
      }
      let accept = true
      const refuse = () => {
        accept = false
      }
      window.addEventListener("resize", refuse)
      const unsubscribe = source.subscribe(() => {
        if (!proposalHolds()) refuse()
      })
      let outer = 0
      let inner = 0
      let previewDone = false
      let panesDone = false
      let finishPreview = () => {}
      let resolvePreview = () => {}
      const releasePanes = () => {
        if (panesDone) return
        panesDone = true
        keepPanePreview = false
        if (!ownsDragResources(phase, made) && phase.kind !== "idle") return
        scope.removeAttribute(marks.takesSpare)
        releasePreview()
      }
      const previewReleased = new Promise<void>((resolve) => {
        resolvePreview = resolve
        finishPreview = () => {
          if (previewDone) return
          previewDone = true
          if (endPreview === finishPreview) endPreview = null
          releasePanes()
          resolve()
        }
        endPreview = finishPreview
      })
      const commit = () => {
        inner = 0
        release()
        const finish = heldUnmark
        heldUnmark = null
        if (!ownsDragResources(phase, made)) {
          finishPreview()
          return
        }
        if (accept && proposalHolds()) {
          source.commitDrop({ carried: what, target: aim.target, zone: aim.zone, room })
        } else {
          scope.removeAttribute(marks.takesSpare)
          releasePreview()
        }
        finish?.()
        const wanted = placementStamp(source.layout()?.columns ?? null)
        if (accept) keepPanePreview = true
        requestAnimationFrame(() => {
          if (!previewDone) {
            previewDone = true
            if (endPreview === finishPreview) endPreview = null
            resolvePreview()
          }
          const holdPanes = (left: number) => {
            if (panesDone) return
            const painted = paintedStamp(scope)
            if (!accept || painted === null || painted === wanted || left <= 1) {
              releasePanes()
              return
            }
            requestAnimationFrame(() => holdPanes(left - 1))
          }
          holdPanes(accept ? 3 : 1)
        })
      }
      outer = requestAnimationFrame(() => {
        outer = 0
        if (!ownsDragResources(phase, made)) {
          release()
          finishPreview()
          return
        }
        inner = requestAnimationFrame(commit)
      })
      const release = () => {
        cancelAnimationFrame(outer)
        cancelAnimationFrame(inner)
        window.removeEventListener("resize", refuse)
        unsubscribe()
        if (releaseDrop === release) releaseDrop = null
      }
      releaseDrop = release
      void Promise.all([
        (flight?.finished ?? Promise.resolve()).catch(() => undefined),
        previewReleased,
      ])
        .then(() => {
          if (!ownsDragResources(phase, made)) return
          const fade = ghost.animate([{ opacity: 0.85 }, { opacity: 0 }], {
            duration: 0,
            fill: "forwards",
          })
          drawing.fade = fade
          return fade.finished.catch(() => undefined)
        })
        .then(() => landed(made))
    }

    const stopWaiting = () => {
      if (!waiting) return
      cancelAnimationFrame(waiting.frame)
      window.clearTimeout(waiting.timer)
      waiting = null
    }

    const inert = new MutationObserver(() => {
      if (scope.closest("[inert]")) send({ kind: "changed" })
    })

    const send = (event: DragEvent<Made>) => {
      const was = phase
      const next = stepDrag(was, event)
      if (next === was) return
      phase = next
      const live = next.kind === "pressed" || next.kind === "carrying"
      if (!live) {
        stopWaiting()
        if (next.kind !== "cancelling" || next.how !== "home") inert.disconnect()
      }
      if (was.kind === "pressed" && next.kind === "idle") was.made?.layer.remove()
      if (was.kind === "pressed" && next.kind === "carrying")
        begin(next.made, next.carried, next.pointerId, next.path[0])
      else if (was.kind === "carrying" && next.kind === "carrying") {
        const { drawing } = next.made
        const at = next.path.at(-1)
        if (at && (at.x !== drawing.pointer.x || at.y !== drawing.pointer.y)) {
          drawing.pointer = { x: at.x, y: at.y }
          next.made.carrier.style.transform = `translate(${at.x}px, ${at.y}px)`
          restLater(next.made, at.t)
        }
        if (!sameAim(next.aim, drawing.shown) && !drawing.frame)
          drawing.frame = requestAnimationFrame(show)
      } else if (was.kind === "carrying" && next.kind === "dropping")
        drop(was.made, next.carried, next.aim)
      else if (next.kind === "cancelling") cancel(next.made, next.how)
    }

    const sample = (event: PointerEvent): PointerSample => ({
      x: event.clientX,
      y: event.clientY,
      t: event.timeStamp,
    })

    const unchanged = () => {
      if (phase.kind === "idle" || phase.kind === "dropping") return true
      const watched = source.watched()
      if (
        layoutNow()?.columns !== seen.columns ||
        watched.length !== seen.watched.length ||
        watched.some((value, index) => value !== seen.watched[index])
      )
        return false
      const { carried: what } = phase
      return what.kind !== "item" || source.holds(what.item)
    }

    const onPointerDown = (event: PointerEvent) => {
      if (event.button !== 0 || phase.kind !== "idle") return
      const target = event.target as Element
      const pressed = target.closest<HTMLElement>(
        `[${marks.dragPane}], [${marks.dragItem}]`,
      )
      if (!pressed || !scope.contains(pressed)) return
      const control = target.closest("button, input, textarea, a, [role='menuitem']")
      if (control && control !== pressed && pressed.contains(control)) return
      const pane = pressed.getAttribute(marks.dragPane) ?? undefined
      const item = pressed.getAttribute(marks.dragItem) ?? undefined
      const what: Carried | null =
        pane !== undefined
          ? { kind: "pane", pane: Number(pane) }
          : item
            ? { kind: "item", item }
            : null
      if (!what) return
      if (!event.isTrusted) event.preventDefault()
      seen = { columns: layoutNow()?.columns, watched: source.watched() }
      const { clientX: x, clientY: y } = event
      send({
        kind: "press",
        carried: what,
        pointerId: event.pointerId,
        at: sample(event),
      })
      inert.observe(document.documentElement, {
        attributes: true,
        attributeFilter: ["inert"],
        subtree: true,
      })
      const pending = { frame: 0, timer: 0 }
      waiting = pending
      pending.frame = requestAnimationFrame(() => {
        pending.timer = window.setTimeout(() => {
          if (waiting !== pending) return
          waiting = null
          if (phase.kind !== "pressed" || phase.made) return
          const made = prepare(what, pressed, x, y)
          send(made ? { kind: "ready", made } : { kind: "changed" })
        }, 0)
      })
    }

    const onPointerMove = (event: PointerEvent) => {
      if (phase.kind !== "pressed" && phase.kind !== "carrying") return
      const wasPressed = phase.kind === "pressed"
      send({
        kind: "move",
        pointerId: event.pointerId,
        buttons: event.buttons,
        at: sample(event),
        targets: carried()?.targets ?? null,
      })
      if (wasPressed && phase.kind === "carrying") event.preventDefault()
    }

    const onSelectStart = (event: Event) => {
      if (phase.kind === "pressed" || phase.kind === "carrying") event.preventDefault()
    }

    const swallowClick = (event: MouseEvent) => {
      event.stopPropagation()
      event.preventDefault()
    }

    const onPointerUp = (event: PointerEvent) => {
      if (phase.kind === "pressed") {
        send({
          kind: "release",
          pointerId: event.pointerId,
          at: sample(event),
          targets: null,
          shown: null,
        })
        return
      }
      if (phase.kind !== "carrying" || event.pointerId !== phase.pointerId) return
      window.addEventListener("click", swallowClick, { capture: true, once: true })
      window.setTimeout(() => window.removeEventListener("click", swallowClick, true), 0)
      const { drawing, targets } = phase.made
      send({
        kind: "release",
        pointerId: event.pointerId,
        at: sample(event),
        targets,
        shown: drawing.outcome ? drawing.shown : null,
      })
    }

    const onLost = () => send({ kind: "lost" })

    const onKeyDown = (event: KeyboardEvent) => {
      if (phase.kind === "idle" || phase.kind === "dropping") return
      if (scope.closest("[inert]")) return
      const said = keyToDrag(event.key)
      if (!said) return
      if (said.kind === "escape" && phase.kind === "carrying") {
        event.preventDefault()
        event.stopPropagation()
      }
      send(said)
    }

    const onChange = () => send({ kind: "changed" })
    const onStore = () => {
      if (!unchanged()) onChange()
    }
    const unsubscribe = source.subscribe(onStore)

    scope.addEventListener("pointerdown", onPointerDown)
    window.addEventListener("pointermove", onPointerMove)
    window.addEventListener("pointerup", onPointerUp)
    window.addEventListener("pointercancel", onLost)
    window.addEventListener("blur", onLost)
    window.addEventListener("resize", onChange)
    window.addEventListener("keydown", onKeyDown, true)
    document.addEventListener("selectstart", onSelectStart)
    return () => {
      active = false
      if (glassFrame !== null) cancelAnimationFrame(glassFrame)
      glassFrame = null
      unsubscribe()
      inert.disconnect()
      scope.removeEventListener("pointerdown", onPointerDown)
      window.removeEventListener("pointermove", onPointerMove)
      window.removeEventListener("pointerup", onPointerUp)
      window.removeEventListener("pointercancel", onLost)
      window.removeEventListener("blur", onLost)
      window.removeEventListener("resize", onChange)
      window.removeEventListener("keydown", onKeyDown, true)
      document.removeEventListener("selectstart", onSelectStart)
      stopWaiting()
      releaseDrop?.()
      endPreview?.()
      const made = phase.kind === "idle" ? null : phase.made
      if (made) releaseMade(made)
      reflectMark(scope, marks.reflow, false)
      reflectMark(scope, marks.pressing, false)
      reflectMark(scope, marks.blur, false)
      phase = idle
      announcer.remove()
    }
  }, [root, source, options])
}
