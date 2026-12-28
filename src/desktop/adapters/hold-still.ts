import { durationToken, motionToken } from "./motion"

export const slideAnimation = "desktop-slide"

export const dockAnimation = "desktop-dock"

export function slideFrom(element: HTMLElement, shift: number): Animation | null {
  if (Math.abs(shift) < 0.5 || typeof element.animate !== "function") return null
  const duration = durationToken(element, "--desktop-slow")
  if (duration === 0) return null
  return element.animate(
    [{ transform: `translateX(${shift}px)` }, { transform: "none" }],
    {
      duration,
      easing: motionToken(element, "--desktop-out") ?? "ease-out",
      id: slideAnimation,
    },
  )
}

const held = new WeakMap<Animation, Set<Animation>>()

export function startOnceDrawn(animations: readonly Animation[]): void {
  const waiting = new Set(animations)
  waiting.forEach((animation) => {
    animation.playbackRate = 0
    held.set(animation, waiting)
  })
  requestAnimationFrame(() =>
    requestAnimationFrame(() =>
      waiting.forEach((animation) => {
        held.delete(animation)
        animation.playbackRate = 1
      }),
    ),
  )
}

function shiftOf(keyframe: Keyframe | undefined): number {
  const transform = typeof keyframe?.transform === "string" ? keyframe.transform : ""
  const match = /translateX\((-?[\d.]+)px\)/.exec(transform)
  return match ? Number.parseFloat(match[1]) : 0
}

export function holdStill(element: HTMLElement): Animation[] {
  const counters: Animation[] = []
  for (let above = element.parentElement; above; above = above.parentElement) {
    for (const slide of above.getAnimations()) {
      if (slide.id !== slideAnimation || !(slide.effect instanceof KeyframeEffect))
        continue
      const shift = shiftOf(slide.effect.getKeyframes()[0])
      if (shift === 0) continue
      const timing = slide.effect.getTiming()
      const counter = element.animate(
        [{ transform: `translateX(${-shift}px)` }, { transform: "none" }],
        {
          duration: timing.duration,
          easing: timing.easing,
          composite: "add",
        },
      )
      if (slide.currentTime !== null) counter.currentTime = slide.currentTime
      const waiting = held.get(slide)
      if (waiting) {
        counter.playbackRate = 0
        waiting.add(counter)
      }
      counters.push(counter)
    }
  }
  return counters
}
