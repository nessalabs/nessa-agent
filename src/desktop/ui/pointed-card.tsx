import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { lastInputWasKey } from "../adapters/last-input"
import { placeTooltip, type TooltipPlacement } from "../model/tooltip-placement"
import "./pointed-card.css"

const spacing = { gap: 10, margin: 8 } as const
const caretInset = 18

type Place = TooltipPlacement & { readonly caret: number }

export function PointedCard({
  label,
  anchor,
  opener,
  className,
  onDismiss,
  children,
}: {
  label: string
  anchor: () => HTMLElement | null
  opener?: () => HTMLElement | null
  className?: string
  onDismiss: (by: "press" | "escape") => void
  children: ReactNode
}) {
  const card = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<Place | null>(null)
  const latest = useRef({ anchor, opener, onDismiss })
  latest.current = { anchor, opener, onDismiss }
  useLayoutEffect(() => {
    const settle = () => {
      const at = latest.current.anchor()?.getBoundingClientRect()
      const surface = card.current
      if (!at || !surface) return
      const width = surface.offsetWidth
      const spot = placeTooltip(
        at,
        { width, height: surface.offsetHeight },
        { width: innerWidth, height: innerHeight },
        { spacing },
      )
      const middle = at.left + at.width / 2 - spot.x
      setPlace({
        ...spot,
        caret: Math.max(caretInset, Math.min(middle, width - caretInset)),
      })
    }
    settle()
    window.addEventListener("resize", settle)
    return () => window.removeEventListener("resize", settle)
  }, [])
  useEffect(() => {
    const active = document.activeElement
    const byPress = !lastInputWasKey() && latest.current.opener?.()?.contains(active)
    const before = byPress ? null : active
    const surface = card.current
    const menuOver = () =>
      document.querySelector('[role="menu"][data-state="open"]') !== null
    const pressed = ({ target }: PointerEvent) => {
      if (!(target instanceof Element) || menuOver()) return
      if (surface?.contains(target) || target.closest('[role="menu"]')) return
      if (latest.current.opener?.()?.contains(target)) return
      latest.current.onDismiss("press")
    }
    const keyed = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing || menuOver()) return
      event.preventDefault()
      event.stopPropagation()
      latest.current.onDismiss("escape")
    }
    window.addEventListener("pointerdown", pressed, true)
    window.addEventListener("keydown", keyed, true)
    return () => {
      window.removeEventListener("pointerdown", pressed, true)
      window.removeEventListener("keydown", keyed, true)
      const now = document.activeElement
      const held = now === null || now === document.body || surface?.contains(now)
      if (held && before instanceof HTMLElement && before.isConnected)
        before.focus({ preventScroll: true })
    }
  }, [])
  return createPortal(
    <PopoverSurface
      ref={card}
      role="dialog"
      aria-label={label}
      data-cover="pointed-card"
      data-side={place?.side}
      className={["pointed-card pointed-caret", className].filter(Boolean).join(" ")}
      style={
        (place
          ? { left: place.x, top: place.y, "--caret-x": `${place.caret}px` }
          : { left: 0, top: 0 }) as CSSProperties
      }
    >
      {children}
    </PopoverSurface>,
    document.body,
  )
}
