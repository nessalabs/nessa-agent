import { durationToken } from "../../../adapters/motion"

const disclosureControl =
  '[data-slot="tool-trace-line"], [data-slot="tool-trace-step"], [data-slot="tool-trace-earlier"], .workspace-message-caption-button'

function traceMoving(trace: Element): boolean {
  const animated = trace as Element & {
    getAnimations?: (options?: { subtree?: boolean }) => { playState: string }[]
  }
  if (!animated.getAnimations) return false
  let animations: { playState: string }[]
  try {
    animations = animated.getAnimations({ subtree: true })
  } catch {
    animations = animated.getAnimations()
  }
  return animations.some((animation) => animation.playState === "running")
}

export function followTranscriptEnd(scroller: HTMLElement, following: boolean): void {
  if (!following || scroller.hasAttribute("data-disclosure-hold")) return
  scroller.scrollTop = scroller.scrollHeight
}

export function watchToolDisclosure(
  scroller: HTMLElement,
  onRelease: () => void,
): () => void {
  let frame = 0
  let holding = false
  let disposed = false
  const view = () => scroller.ownerDocument.defaultView ?? window
  const cancelPending = () => {
    view().cancelAnimationFrame(frame)
    frame = 0
  }
  const release = () => {
    if (disposed || !holding) return
    holding = false
    cancelPending()
    scroller.removeAttribute("data-disclosure-hold")
    onRelease()
  }
  const arm = (control: Element) => {
    cancelPending()
    holding = true
    scroller.setAttribute("data-disclosure-hold", "")
    const current = view()
    const trace = control.closest("[data-slot='tool-trace']") ?? control
    const motion = durationToken(scroller, "--nessa-motion-duration-normal")
    const started = current.performance.now()
    const watch = () => {
      if (disposed || !holding) return
      const elapsed = current.performance.now() - started
      if (elapsed >= 1000) {
        release()
        return
      }
      if (elapsed < motion || traceMoving(trace)) {
        frame = current.requestAnimationFrame(watch)
        return
      }
      frame = current.requestAnimationFrame(release)
    }
    frame = current.requestAnimationFrame(watch)
  }
  const onClick = (event: Event) => {
    if (disposed) return
    const target = event.target
    if (!(target instanceof Element)) return
    const control = target.closest(disclosureControl)
    if (!control || !scroller.contains(control)) return
    arm(control)
  }
  scroller.addEventListener("click", onClick, true)
  return () => {
    disposed = true
    scroller.removeEventListener("click", onClick, true)
    cancelPending()
    holding = false
    scroller.removeAttribute("data-disclosure-hold")
  }
}
