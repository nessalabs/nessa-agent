import { useLayoutEffect, useSyncExternalStore } from "react"
import { motionInEffect, parseMotionChoice } from "../model/motion"
import { storedPreference } from "./stored-preference"

/**
 * The motion the person chose (`model/motion.ts`), remembered like the
 * window's other preferences, and the motion in effect, carried on the
 * page's root as `data-motion` for the stylesheet and every script.
 */
const motionPreference = storedPreference({
  key: "nessa.desktop.motion",
  event: "nessa:desktop-motion",
  parse: parseMotionChoice,
})

export const useMotionPreference = motionPreference.usePreference

const systemQuery = "(prefers-reduced-motion: reduce)"

function subscribeToSystem(listener: () => void) {
  if (typeof matchMedia === "undefined") return () => {}
  const query = matchMedia(systemQuery)
  query.addEventListener("change", listener)
  return () => query.removeEventListener("change", listener)
}

const systemReduces = () =>
  typeof matchMedia !== "undefined" && matchMedia(systemQuery).matches

/**
 * Keeps the root's `data-motion` to the motion in effect, before the first
 * paint and whenever the choice or the system's setting changes. Mounted
 * once, by the window.
 */
export function useMotionInEffect(): void {
  const [choice] = useMotionPreference()
  const system = useSyncExternalStore(subscribeToSystem, systemReduces, () => false)
  useLayoutEffect(() => {
    const root = document.documentElement
    const motion = motionInEffect(choice, system)
    if (root.dataset.motion === motion) return
    // The first answer lands before the first paint, with nothing yet to start.
    if (root.dataset.motion === undefined) root.dataset.motion = motion
    else withoutStartingMotion(document, () => (root.dataset.motion = motion))
  }, [choice, system])
}

/** What `withoutStartingMotion` needs of an animation: the browser's `Animation`. */
export interface RunningAnimation {
  readonly effect: { getComputedTiming(): { endTime?: number | CSSNumberish } } | null
  finish(): void
}

/**
 * Makes `change` — a change to how much the window moves — without starting
 * anything moving. The stylesheet turns motion down by taking animations
 * away (`animation: none`) and up by giving them back, and an animation
 * given back is a new one: every open surface would replay its entrance,
 * fading in over what is under it. So the animations the change started are
 * finished on the spot, at their end state, before the frame is painted.
 * Endless ones — a shimmer, the drifting light — are motion the person just
 * asked for and keep running. Animations already running before the change
 * are left alone.
 */
export function withoutStartingMotion(
  page: { getAnimations?: () => RunningAnimation[] },
  change: () => void,
): void {
  if (typeof page.getAnimations !== "function") {
    change()
    return
  }
  // Reading the animations brings the page's style up to date, so these are
  // the ones running before the change, and the next read the ones after it.
  const before = new Set(page.getAnimations())
  change()
  for (const animation of startedBy(before, page.getAnimations())) animation.finish()
}

/** The animations in `after` that were not in `before` and end on their own. */
export function startedBy<A extends RunningAnimation>(
  before: ReadonlySet<A>,
  after: readonly A[],
): A[] {
  return after.filter((animation) => {
    if (before.has(animation)) return false
    const end = Number(animation.effect?.getComputedTiming().endTime ?? Infinity)
    return Number.isFinite(end)
  })
}

/** Whether the window moves less now: for motion no duration token covers, such as scrolling. */
export function reducedMotion(): boolean {
  return (
    typeof document !== "undefined" &&
    document.documentElement.dataset.motion === "reduced"
  )
}
