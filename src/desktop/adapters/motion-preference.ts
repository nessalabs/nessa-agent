import { useLayoutEffect, useSyncExternalStore } from "react"
import { motionInEffect, parseMotionChoice } from "../model/motion"
import { storedPreference } from "./stored-preference"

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

export function useMotionInEffect(): void {
  const [choice] = useMotionPreference()
  const system = useSyncExternalStore(subscribeToSystem, systemReduces, () => false)
  useLayoutEffect(() => {
    const root = document.documentElement
    const motion = motionInEffect(choice, system)
    if (root.dataset.motion === motion) return
    if (root.dataset.motion === undefined) root.dataset.motion = motion
    else withoutStartingMotion(document, () => (root.dataset.motion = motion))
  }, [choice, system])
}

export interface RunningAnimation {
  readonly effect: { getComputedTiming(): { endTime?: number | CSSNumberish } } | null
  finish(): void
}

export function withoutStartingMotion(
  page: { getAnimations?: () => RunningAnimation[] },
  change: () => void,
): void {
  if (typeof page.getAnimations !== "function") {
    change()
    return
  }
  const before = new Set(page.getAnimations())
  change()
  for (const animation of startedBy(before, page.getAnimations())) animation.finish()
}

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

export function reducedMotion(): boolean {
  return (
    typeof document !== "undefined" &&
    document.documentElement.dataset.motion === "reduced"
  )
}
