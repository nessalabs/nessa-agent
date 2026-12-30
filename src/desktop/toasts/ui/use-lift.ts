import { useContext, useLayoutEffect, type RefObject } from "react"
import { underCover } from "../../ui/cover"
import { ClearPlacesContext } from "../../ui/clear-places"
import { liftOver, liftWithin } from "../model/lift"

const GAP = 8

const isHidden = (place: Element) =>
  underCover(place) || place.closest('[aria-hidden="true"]') !== null

export function useLift(stack: RefObject<HTMLElement | null>, isHeld: boolean): void {
  const places = useContext(ClearPlacesContext)
  useLayoutEffect(() => {
    const element = stack.current
    if (!places || !element) return
    let frame = 0
    const follow = () => {
      const lift = Number(element.dataset.lift ?? 0)
      const { left, right, top, bottom } = element.getBoundingClientRect()
      const rest = { left, right, top: top + lift, bottom: bottom + lift }
      const room = { ceiling: GAP, gap: GAP }
      const next = isHeld
        ? liftWithin(rest, lift, room)
        : liftOver(
            rest,
            places
              .all()
              .filter((place) => !isHidden(place))
              .map((place) => place.getBoundingClientRect())
              .filter((area) => area.width > 0 && area.height > 0),
            room,
          )
      if (next !== lift) {
        element.dataset.lift = `${next}`
        element.style.setProperty("--toast-lift", `${next}px`)
      }
      frame = requestAnimationFrame(follow)
    }
    follow()
    return () => cancelAnimationFrame(frame)
  }, [places, stack, isHeld])
}
