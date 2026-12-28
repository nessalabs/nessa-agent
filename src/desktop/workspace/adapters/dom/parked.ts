import { useEffect, useLayoutEffect, useState, type RefObject } from "react"
import { dockAnimation } from "../../../adapters/hold-still"

export function useParkedAfterSlide(
  ref: RefObject<HTMLElement | null>,
  away: boolean,
  heldBy = "[data-spare-held], [data-peek]",
): boolean {
  const [parked, setParked] = useState(away)
  useEffect(() => {
    if (!away) {
      setParked(false)
      return
    }
    const node = ref.current
    let done = false
    const park = () => {
      if (!done) setParked(true)
    }
    let frame = 0
    const look = () => {
      if (node?.closest(heldBy)) {
        frame = requestAnimationFrame(look)
        return
      }
      const slide = slideOf(node)
      if (!slide) return park()
      slide.finished.then(park, () => {
        if (!done) frame = requestAnimationFrame(look)
      })
    }
    frame = requestAnimationFrame(look)
    return () => {
      done = true
      cancelAnimationFrame(frame)
    }
  }, [away, ref, heldBy])
  return away && parked
}

function slideOf(node: HTMLElement | null): Animation | null {
  if (!node || typeof node.getAnimations !== "function") return null
  for (const animation of node.getAnimations()) {
    const property = (animation as Animation & { transitionProperty?: string })
      .transitionProperty
    const slides = property === "transform" || animation.id === dockAnimation
    if (slides && animation.playState !== "finished") return animation
  }
  return null
}

export function useFocusLeavesOnFold(ref: RefObject<HTMLElement | null>, away: boolean) {
  useLayoutEffect(() => {
    const node = ref.current
    const held = node?.ownerDocument.activeElement
    if (away && held instanceof HTMLElement && node?.contains(held)) held.blur()
  }, [away, ref])
}

export function slidingGuards(sliding: boolean) {
  if (!sliding) return {}
  const stop = (event: { preventDefault(): void; stopPropagation(): void }) => {
    event.preventDefault()
    event.stopPropagation()
  }
  return {
    onPointerDownCapture: stop,
    onMouseDownCapture: stop,
    onClickCapture: stop,
    onContextMenuCapture: stop,
    onFocusCapture: (event: { target: EventTarget }) => {
      if (event.target instanceof HTMLElement) event.target.blur()
    },
  }
}
