import { useLayoutEffect, useRef, useState } from "react"

const gap = 8

export function useClearsComposer(open: boolean, side: "top" | "bottom") {
  const trigger = useRef<HTMLButtonElement>(null)
  const [sideOffset, setSideOffset] = useState(gap)
  useLayoutEffect(() => {
    const button = trigger.current
    const composer = button?.closest(".desktop-home[data-page]")
      ? null
      : button?.closest(".desktop-composer")
    if (!open || !button) return
    const past =
      side === "top" && composer
        ? button.getBoundingClientRect().top - composer.getBoundingClientRect().top
        : 0
    setSideOffset(past + gap)
  }, [open, side])
  return { trigger, sideOffset }
}
