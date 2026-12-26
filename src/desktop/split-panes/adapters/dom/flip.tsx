import { Component, type ReactNode, type RefObject } from "react"
import {
  dockAnimation,
  slideAnimation,
  startOnceDrawn,
} from "../../../adapters/hold-still"
import { letGoOfDragPreview } from "./drag"
import { marks, reflectMark } from "./marks"
import { durationToken, motionToken } from "../../../adapters/motion"

interface Rects {
  readonly panes: Map<string, DOMRect>
  readonly slides: Map<string, DOMRect>
  readonly regions: Map<string, DOMRect>
}
/**
 * What kind of change is flown: `drawer`, a side column folding or unfolding
 * with the panes as they were — everything beside it follows on the
 * drawer's curve (`--desktop-drawer`); `layout`, the panes themselves
 * rearranged, on the flight's (`--desktop-flight`).
 */
type Motion = "drawer" | "layout"
type Snapshot = {
  readonly root: HTMLElement
  readonly rects: Rects
  readonly motion: Motion
}

/** The duration a kind of change flies for, from the window's tokens. */
const durationOf = (root: HTMLElement, motion: Motion) =>
  durationToken(root, motion === "drawer" ? "--desktop-drawer" : "--desktop-flight")

function measure(root: HTMLElement): Rects {
  const rects: Rects = { panes: new Map(), slides: new Map(), regions: new Map() }
  root.querySelectorAll<HTMLElement>("[data-flip][data-flip-id]").forEach((element) => {
    const id = element.dataset.flipId ?? ""
    const flip = element.dataset.flip
    const map =
      flip === "pane" ? rects.panes : flip === "region" ? rects.regions : rects.slides
    map.set(id, element.getBoundingClientRect())
  })
  return rects
}

const moved = (a: DOMRect, b: DOMRect) =>
  Math.abs(a.left - b.left) >= 0.5 ||
  Math.abs(a.top - b.top) >= 0.5 ||
  Math.abs(a.width - b.width) >= 0.5 ||
  Math.abs(a.height - b.height) >= 0.5

/** A pane where it landed, read with everything else before any flight starts. */
interface Landed {
  readonly pane: HTMLElement
  readonly to: DOMRect
  /** Each child and where it sits in the pane. */
  readonly children: readonly { element: HTMLElement; top: number }[]
}

/** How many steps a pane's flight, and what rides in it, is sampled in. */
const flightSteps = 14

/**
 * A sideways shift from `shift` to none, sampled on `ease` in the steps a
 * pane flies in (`flyPane`), so played linearly beside it the two agree at
 * every frame.
 */
function sampled(shift: number, ease: (t: number) => number): Keyframe[] {
  return Array.from({ length: flightSteps + 1 }, (_, i) => ({
    transform: `translateX(${shift * (1 - ease(i / flightSteps))}px)`,
  }))
}

/**
 * FLIP with scale correction: the pane's box travels and resizes from `from`
 * to `to` by transform, while its children counter-scale on the same curve,
 * so the text, laid out once at its final size, never stretches. Both scale
 * about the pane's centre, so what is centred in it glides from its old
 * centre to its new one. It only writes: what it needs of the page was read
 * beforehand (`Landed`), so flights begun one after another never make the
 * page lay out again between them.
 */
export function flyPane(
  { pane, to, children }: Landed,
  from: DOMRect,
  duration: number,
  ease: (t: number) => number = (t) => 1 - Math.pow(1 - t, 3.2),
): Animation[] {
  const steps = flightSteps
  const dx = from.left + from.width / 2 - (to.left + to.width / 2)
  const dy = from.top + from.height / 2 - (to.top + to.height / 2)
  const sx = from.width / to.width
  const sy = from.height / to.height
  const box: Keyframe[] = []
  const inner: Keyframe[] = []
  for (let i = 0; i <= steps; i++) {
    const e = ease(i / steps)
    const x = sx + (1 - sx) * e
    const y = sy + (1 - sy) * e
    box.push({
      transform: `translate(${dx * (1 - e)}px, ${dy * (1 - e)}px) scale(${x}, ${y})`,
    })
    inner.push({ transform: `scale(${1 / x}, ${1 / y})` })
  }
  const timing: KeyframeAnimationOptions = { duration, easing: "linear" }
  pane.style.transformOrigin = "50% 50%"
  return [
    pane.animate(box, timing),
    ...children.map(({ element, top }) => {
      // The pane's centre, in the child's own box.
      element.style.transformOrigin = `${to.width / 2}px ${to.height / 2 - top}px`
      return element.animate(inner, timing)
    }),
  ]
}

/**
 * A `cubic-bezier(x1, y1, x2, y2)` timing as a function of progress, so a
 * flight sampled in steps keeps the curve the columns beside it move on.
 * Anything else is ease-out.
 */
export function curveOf(easing: string): (t: number) => number {
  const match = /cubic-bezier\(([^)]*)\)/.exec(easing)
  const points = match?.[1].split(",").map(Number)
  if (!points || points.length !== 4 || points.some(Number.isNaN))
    return (t) => 1 - Math.pow(1 - t, 3.2)
  const [x1, y1, x2, y2] = points
  const at = (a: number, b: number, u: number) =>
    3 * a * u * (1 - u) ** 2 + 3 * b * u ** 2 * (1 - u) + u ** 3
  return (t) => {
    if (t <= 0) return 0
    if (t >= 1) return 1
    // The curve's parameter whose x is `t`, by bisection: monotone in x.
    let low = 0
    let high = 1
    for (let i = 0; i < 24; i++) {
      const mid = (low + high) / 2
      if (at(x1, x2, mid) < t) low = mid
      else high = mid
    }
    return at(y1, y2, (low + high) / 2)
  }
}

function resizeRegions(root: HTMLElement, from: Rects): Animation[] {
  const regions = [
    ...root.querySelectorAll<HTMLElement>('[data-flip="region"][data-flip-id]'),
  ].flatMap((element) => {
    const before = from.regions.get(element.dataset.flipId ?? "")
    if (!before || before.width === 0) return []
    const { position, flexGrow, marginLeft, marginRight } = getComputedStyle(element)
    if (position === "absolute") return []
    return [{ element, before, grows: Number(flexGrow) > 0, marginLeft, marginRight }]
  })
  const resizing: Animation[] = []
  const curve = curveOf(motionToken(root, "--desktop-ease") ?? "linear")
  const timing = { duration: durationOf(root, "drawer"), easing: "linear" }
  const give = (
    element: HTMLElement,
    side: "marginLeft" | "marginRight",
    margin: string,
    room: number,
  ) => {
    if (Math.abs(room) < 0.5) return
    const rest = Number.parseFloat(margin) || 0
    resizing.push(
      element.animate(
        Array.from({ length: flightSteps + 1 }, (_, step) => ({
          [side]: `${rest + room * (1 - curve(step / flightSteps))}px`,
        })),
        timing,
      ),
    )
  }
  for (const { element, before, marginLeft } of regions) {
    const now = element.getBoundingClientRect()
    if (now.width > 0) give(element, "marginLeft", marginLeft, before.left - now.left)
  }
  for (const { element, before, grows, marginRight } of regions.reverse()) {
    if (!grows) continue
    const now = element.getBoundingClientRect()
    if (now.width > 0) give(element, "marginRight", marginRight, now.right - before.right)
  }
  return resizing
}

function play(root: HTMLElement, from: Rects, motion: Motion) {
  const flying: Animation[] = [
    ...(motion === "drawer" ? resizeRegions(root, from) : []),
    ...moveDockedColumns(root, from, motion),
  ]
  const shifted = new Map<HTMLElement, number>()
  // Where everything landed, read before anything starts: a slide begun first
  // would be read back into the place of what it carries, and every write
  // between two reads lays the page out again.
  const landed = [
    ...root.querySelectorAll<HTMLElement>('[data-flip="slide"][data-flip-id]'),
  ].map((element) => ({ element, after: element.getBoundingClientRect() }))
  const panes: { landed: Landed; before: DOMRect }[] = []
  // A pane that was not there before enters from the grid's edge it lands
  // against — by translation alone, painted and at its size throughout.
  const entering: { pane: HTMLElement; dx: number; dy: number }[] = []
  const grid = root
    .querySelector<HTMLElement>(".split-panes-grid")
    ?.getBoundingClientRect()
  for (const pane of root.querySelectorAll<HTMLElement>(
    '[data-flip="pane"][data-flip-id]',
  )) {
    const to = pane.getBoundingClientRect()
    const before = from.panes.get(pane.dataset.flipId ?? "")
    if (!before && grid && from.panes.size > 0) {
      const near = (a: number, b: number) => Math.abs(a - b) <= 1
      const dx = near(to.right, grid.right) && to.left > grid.left + 1 ? to.width : 0
      const dy =
        dx === 0 && near(to.bottom, grid.bottom) && to.top > grid.top + 1 ? to.height : 0
      if (dx || dy) entering.push({ pane, dx, dy })
      continue
    }
    // A settled drop has already previewed where these panes land. Its
    // stationary contents need no counter-scale offsets (flip.test.tsx).
    if (!before || !moved(before, to)) continue
    if (motion === "drawer" && pane.closest('[data-flip="region"]')) continue
    panes.push({
      before,
      landed: {
        pane,
        to,
        children: Array.from(pane.children, (child) => ({
          element: child as HTMLElement,
          top: (child as HTMLElement).offsetTop,
        })),
      },
    })
  }
  // A flown pane carries everything in it sideways by its centre's shift:
  // its contents counter-scale, so they only travel (`flyPane`).
  panes.forEach(({ landed, before }) => {
    const { to } = landed
    shifted.set(landed.pane, before.left + before.width / 2 - (to.left + to.width / 2))
  })
  const slides: { element: HTMLElement; own: number; inPane: boolean }[] = []
  landed.forEach(({ element, after }) => {
    const before = from.slides.get(element.dataset.flipId ?? "")
    if (!before || element.dataset.flipDocked) return
    const outer = element.parentElement?.closest<HTMLElement>(
      '[data-flip="slide"], [data-flip="pane"]',
    )
    const inPane = outer?.dataset.flip === "pane"
    // Only what is on screen slides; a column folding away has its own
    // transition. A host marks it hidden from assistive tech as it folds,
    // and may make it inert only once it has slid away. What a pane holds
    // is on screen with its pane, said aloud or not (a pane's unshown name).
    // What a cover hides is inert too, but on screen under it: it slides with
    // its cover, or the cover's slide would show it (`ui/cover.ts`).
    if (
      !inPane &&
      element.closest('[inert]:not([data-under-cover]), [aria-hidden="true"]')
    )
      return
    const carried = (outer && shifted.get(outer)) ?? 0
    const dx = before.left - after.left
    shifted.set(element, dx)
    const own = dx - carried
    if (Math.abs(own) < 0.5) return
    slides.push({ element, own, inPane })
  })
  // A settled preview can leave nothing to animate. Resolving root styles
  // then does work for no flight (flip.test.tsx holds this no-flight path).
  const moving = [
    ...panes.map(({ landed }) => landed.pane),
    ...entering.map((e) => e.pane),
  ]
  if (slides.length === 0 && panes.length === 0 && entering.length === 0)
    return { flying, moving }
  const ease = motionToken(root, "--desktop-ease") ?? "linear"
  const duration = durationOf(root, motion)
  // Every pane keeps the columns' curve, frame for frame.
  const curve = curveOf(ease)
  slides.forEach(({ element, own, inPane }) => {
    flying.push(
      inPane
        ? // In a pane, on the pane's clock and its sampled curve, so the two
          // cancel frame for frame. Over whatever transform it keeps of its
          // own (a pane's hidden name sits lower). No `slideAnimation` id:
          // `holdStill` answers columns' slides, and undoing this one alone
          // would leave what is in it riding the pane.
          element.animate(sampled(own, curve), {
            duration,
            easing: "linear",
            composite: "add",
          })
        : // On the panes' sampled curve too, so a column, a cover and the
          // panes it covers keep one place to each other on every frame: on
          // the browser's own easing a column ran up to 8px ahead of a pane
          // beside it mid-drawer, and a cover's edge showed the pane under it.
          element.animate(sampled(own, curve), {
            duration,
            easing: "linear",
            id: slideAnimation,
          }),
    )
  })
  panes.forEach(({ landed, before }) => {
    flying.push(...flyPane(landed, before, duration, curve))
  })
  entering.forEach(({ pane, dx, dy }) => {
    flying.push(
      pane.animate(
        [{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }],
        { duration, easing: ease },
      ),
    )
  })
  return { flying, moving }
}

function columnTransitions(root: HTMLElement, motion: Motion): CSSTransition[] {
  const columns = new Set<HTMLElement>()
  root.querySelectorAll<HTMLElement>('[data-flip="slide"]').forEach((slide) => {
    if (slide.closest('[data-flip="pane"]')) return
    columns.add(slide)
    if (slide.parentElement) columns.add(slide.parentElement)
  })
  const duration = durationOf(root, motion)
  return [...columns].flatMap((column) => {
    const transitions = (column.getAnimations?.() ?? []).filter(
      (animation): animation is CSSTransition => "transitionProperty" in animation,
    )
    slideOf(transitions)?.effect?.updateTiming({ duration })
    return transitions
  })
}

const slideOf = (transitions: readonly CSSTransition[]) =>
  transitions.find(({ transitionProperty }) => transitionProperty === "transform")

function moveDockedColumns(root: HTMLElement, from: Rects, motion: Motion): Animation[] {
  return [...root.querySelectorAll<HTMLElement>("[data-flip-docked]")].flatMap(
    (column) => {
      const before = from.slides.get(column.dataset.flipId ?? "")
      if (!before || before.width === 0) return []
      const landing = slideOf(
        (column.getAnimations?.() ?? []).filter(
          (animation): animation is CSSTransition => "transitionProperty" in animation,
        ),
      )?.effect as KeyframeEffect | undefined
      if (landing) {
        const transform = String(landing.getKeyframes().at(-1)?.transform ?? "none")
        landing.setKeyframes([{ transform }, { transform }])
      }
      const after = column.getBoundingClientRect()
      const side = column.dataset.flipDocked === "right" ? "right" : "left"
      const room = side === "left" ? before.left - after.left : after.right - before.right
      if (Math.abs(room) < 0.5) return []
      const curve = curveOf(motionToken(root, "--desktop-ease") ?? "linear")
      const style = getComputedStyle(column)
      const rest = Number.parseFloat(style[side]) || 0
      const shift = before.left - after.left
      return [
        column.animate(
          motion === "drawer"
            ? Array.from({ length: flightSteps + 1 }, (_, step) => ({
                [side]: `${rest + room * (1 - curve(step / flightSteps))}px`,
              }))
            : Array.from({ length: flightSteps + 1 }, (_, step) => ({
                translate: `${shift * (1 - curve(step / flightSteps))}px`,
              })),
          {
            duration: durationOf(root, motion),
            easing: "linear",
            id: dockAnimation,
          },
        ),
      ]
    },
  )
}

export class FlipScope extends Component<{
  /** What the layout looks like, ignoring sizes; motion plays when it changes. */
  shape: string
  /**
   * Which side columns are open. A change of these alone — the panes as they
   * were — is a drawer: the columns and panes beside it follow on the
   * drawer's curve.
   */
  columns?: string
  root: RefObject<HTMLElement | null>
  children: ReactNode
}> {
  private flights: Animation[] = []
  private moving: HTMLElement[] = []
  private playing: Motion | null = null
  private shown = false
  private showing = 0

  componentDidMount() {
    this.showing = requestAnimationFrame(() => {
      this.shown = true
    })
  }
  private scope: HTMLElement | null = null

  private release() {
    const flights = this.flights
    this.flights = []
    this.playing = null
    flights.forEach((flight) => flight.cancel())
    this.moving.forEach((pane) => pane.removeAttribute(marks.flying))
    this.moving = []
    if (this.scope) {
      reflectMark(this.scope, marks.flipping, false)
      this.scope.removeAttribute(marks.measuring)
    }
    this.scope = null
  }

  getSnapshotBeforeUpdate(
    previous: Readonly<{ shape: string; columns?: string }>,
  ): Snapshot | null {
    const root = this.props.root.current
    const panesChanged = previous.shape !== this.props.shape
    const columnsChanged = previous.columns !== this.props.columns
    if ((!panesChanged && !columnsChanged) || !root || !this.shown) return null
    // A side column folded for a split's room, while the grid holds it in
    // the row until the new boxes paint (`data-spare-held`): one change,
    // flown once with the boxes, from where everything stood — never a
    // drawer first and the boxes after it.
    if (!panesChanged && root.hasAttribute("data-spare-held")) return null
    const motion: Motion = panesChanged || this.playing === "layout" ? "layout" : "drawer"
    // Zero for this kind — reduced motion, or a layout's instant landing
    // (#914): nothing to measure for.
    if (durationOf(root, motion) === 0) return null
    // Read mid-flight too: a change during a flight starts from where things are now.
    return { root, rects: measure(root), motion }
  }

  componentDidUpdate(
    previous: Readonly<{ shape: string; columns?: string }>,
    _state: unknown,
    snapshot: Snapshot | null,
  ) {
    const root = this.props.root.current
    if (root !== this.scope) {
      this.release()
      this.scope = root
    }
    if (!root) return
    const from = snapshot?.root === root ? snapshot.rects : null
    // A drag's preview put panes where this change puts them: measured through
    // it before the change, it is let go before measuring where they landed,
    // so a drop that lands where it previewed has nowhere to fly. With less
    // motion nothing is measured, but the preview goes all the same: left
    // on, it would draw the landed panes moved again.
    if (previous.shape !== this.props.shape) letGoOfDragPreview(root)
    const changed =
      previous.shape !== this.props.shape || previous.columns !== this.props.columns
    if (!from && !changed) return
    const previousFlights = this.flights
    const previousMoving = this.moving
    this.flights = []
    this.moving = []
    this.playing = null
    previousFlights.forEach((flight) => flight.cancel())
    previousMoving.forEach((pane) => pane.removeAttribute(marks.flying))
    if (!from) {
      reflectMark(root, marks.flipping, false)
      if (!this.shown)
        columnTransitions(root, "drawer").forEach((transition) => transition.finish())
      return
    }
    // Measure the new layout with content visible; the flight changes transforms only.
    reflectMark(root, marks.flipping, true)
    root.setAttribute(marks.measuring, "")
    let plan: ReturnType<typeof play>
    try {
      plan = play(root, from, snapshot?.motion ?? "layout")
      plan.moving.forEach((pane) => pane.setAttribute(marks.flying, ""))
    } finally {
      root.removeAttribute(marks.measuring)
    }
    const { flying, moving } = plan
    this.flights = flying
    this.playing = flying.length > 0 ? (snapshot?.motion ?? null) : null
    this.moving = moving
    if (flying.length === 0) {
      reflectMark(root, marks.flipping, false)
      return
    }
    startOnceDrawn([...flying, ...columnTransitions(root, snapshot?.motion ?? "layout")])
    Promise.all(flying.map((flight) => flight.finished))
      .then(() => {
        if (this.flights !== flying || this.scope !== root) return
        moving.forEach((pane) => pane.removeAttribute(marks.flying))
        this.moving = []
        this.playing = null
        reflectMark(root, marks.flipping, false)
      })
      .catch(() => undefined)
  }

  componentWillUnmount() {
    cancelAnimationFrame(this.showing)
    this.release()
  }

  render() {
    return this.props.children
  }
}
