import { useLayoutEffect, useRef, useState } from "react"

const gap = 8
const menuRoom = 240

export function useClearsComposer(open: boolean, asked: "top" | "bottom") {
  const trigger = useRef<HTMLButtonElement>(null)
  const [placed, setPlaced] = useState({ side: asked, sideOffset: gap })
  useLayoutEffect(() => {
    const button = trigger.current
    if (!open || !button) return
    const surface = button.closest(".desktop-home[data-page]")
      ? button
      : (button.closest(".desktop-composer") ?? button)
    const box = surface.getBoundingClientRect()
    const own = button.getBoundingClientRect()
    const above = box.top
    const below = window.innerHeight - box.bottom
    const [room, other] = asked === "top" ? [above, below] : [below, above]
    const turned = room < menuRoom && other > room
    const side = turned ? (asked === "top" ? "bottom" : "top") : asked
    setPlaced({
      side,
      sideOffset: gap + (side === "top" ? own.top - box.top : box.bottom - own.bottom),
    })
  }, [open, asked])
  return { trigger, ...placed }
}
