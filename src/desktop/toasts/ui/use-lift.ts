import { useContext, useLayoutEffect, useRef, useState, type RefObject } from "react"
import { ClearPlacesContext } from "../../ui/clear-places"
import { liftOver } from "../model/lift"

const GAP = 8

export function useLift(stack: RefObject<HTMLElement | null>, isHeld: boolean): number {
  const places = useContext(ClearPlacesContext)
  const [lift, setLift] = useState(0)
  const lifted = useRef(0)
  useLayoutEffect(() => {
    const element = stack.current
    if (!places || !element || isHeld) return
    const place = () => {
      const { left, right, top, bottom } = element.getBoundingClientRect()
      const by = lifted.current
      const areas = places
        .all()
        .filter((kept) => !kept.closest("[inert]"))
        .map((kept) => kept.getBoundingClientRect())
        .filter((area) => area.width > 0 && area.height > 0)
      const next = liftOver({ left, right, top: top + by, bottom: bottom + by }, areas, {
        ceiling: GAP,
        gap: GAP,
      })
      lifted.current = next
      setLift(next)
    }
    const sizes = new ResizeObserver(place)
    const watch = () => {
      sizes.disconnect()
      sizes.observe(element)
      for (const kept of places.all()) {
        sizes.observe(kept)
        if (kept.parentElement) sizes.observe(kept.parentElement)
      }
      place()
    }
    watch()
    const stop = places.subscribe(watch)
    const covers = new MutationObserver(place)
    covers.observe(document.body, { subtree: true, attributeFilter: ["inert"] })
    window.addEventListener("resize", place)
    window.addEventListener("transitionend", place, true)
    return () => {
      stop()
      sizes.disconnect()
      covers.disconnect()
      window.removeEventListener("resize", place)
      window.removeEventListener("transitionend", place, true)
    }
  }, [places, stack, isHeld])
  return lift
}
