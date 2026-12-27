import { useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react"
import { flushSync } from "react-dom"
import { holdStill } from "../adapters/hold-still"
import { durationOf } from "../adapters/motion"
import { titlePlacement, type TitlePlacement } from "../model/column-title"
import "./column-header.css"

export function ColumnHeader({
  title,
  icon,
  action,
  heading: Heading = "h2",
  headingId,
  flipId,
  children,
}: {
  title?: string
  icon?: ReactNode
  action?: ReactNode
  heading?: "h1" | "h2"
  headingId?: string
  flipId?: string
  children?: ReactNode
}) {
  const bar = useRef<HTMLDivElement>(null)
  const sizer = useRef<HTMLSpanElement>(null)
  const end = useRef<HTMLSpanElement>(null)
  const placement = useTitlePlacement(bar, sizer, end, title !== undefined)
  const titled = title !== undefined
  const heading = titled ? (
    <div
      className="desktop-column-title"
      data-placement={placement}
      data-flip={flipId ? "slide" : undefined}
      data-flip-id={flipId}
    >
      {icon}
      <Heading id={headingId}>{title}</Heading>
    </div>
  ) : null
  return (
    <>
      <div
        ref={bar}
        className="desktop-column-bar"
        data-title={titled ? placement : undefined}
      >
        {placement === "inline" ? heading : null}
        {titled ? (
          <span
            ref={sizer}
            className="desktop-column-title desktop-column-sizer"
            data-placement="inline"
            aria-hidden="true"
          >
            {icon}
            <span>{title}</span>
          </span>
        ) : null}
        <span ref={end} className="desktop-column-action">
          {action}
        </span>
      </div>
      {placement === "below" ? heading : null}
      {children}
    </>
  )
}

const pixels = (value: string) => {
  const token = value.trim()
  return token.endsWith("px") ? Number.parseFloat(token) : 0
}

const following = (bar: HTMLElement) => {
  const after: HTMLElement[] = []
  for (let next = bar.nextElementSibling; next; next = next.nextElementSibling)
    if (next instanceof HTMLElement && !next.classList.contains("desktop-column-title"))
      after.push(next)
  return after
}

function useTitlePlacement(
  bar: RefObject<HTMLElement | null>,
  sizer: RefObject<HTMLElement | null>,
  end: RefObject<HTMLElement | null>,
  titled: boolean,
): TitlePlacement {
  const [placement, setPlacement] = useState<TitlePlacement>("below")
  const now = useRef<TitlePlacement | null>(null)
  useLayoutEffect(() => {
    const row = bar.current
    const title = sizer.current
    const action = end.current
    if (!titled || !row || !title || !action || typeof ResizeObserver === "undefined")
      return
    const widths = new Map<Element, number>()
    let frame: number | null = null
    const place = (fromFrame: boolean) => {
      frame = null
      const next = titlePlacement({
        room: (widths.get(row) ?? 0) - (widths.get(action) ?? 0),
        title: widths.get(title) ?? 0,
        now: now.current,
      })
      if (next === now.current) return
      const first = now.current === null
      const below = following(row)
      const style = first ? null : getComputedStyle(row)
      const duration = style ? durationOf(style.getPropertyValue("--desktop-base")) : 0
      const easing = style?.getPropertyValue("--desktop-ease").trim() || "ease"
      const shift = style
        ? pixels(style.getPropertyValue("--desktop-column-title-block"))
        : 0
      now.current = next
      if (fromFrame) flushSync(() => setPlacement(next))
      else setPlacement(next)
      if (first || duration === 0) return
      const moved = row.parentElement?.querySelector<HTMLElement>(
        ":scope > .desktop-column-title, :scope > .desktop-column-bar > .desktop-column-title[data-placement]:not(.desktop-column-sizer)",
      )
      if (moved) {
        if (next === "inline") holdStill(moved)
        moved.animate([{ opacity: 0 }, { opacity: 1 }], { duration, easing })
      }
      const delta = next === "inline" ? shift : -shift
      if (Math.abs(delta) < 0.5) return
      for (const element of below)
        element.animate(
          [{ transform: `translateY(${delta}px)` }, { transform: "none" }],
          { duration, easing, composite: "add" },
        )
    }
    const contentWidth = (element: HTMLElement) => {
      const style = getComputedStyle(element)
      const padding =
        Number.parseFloat(style.paddingLeft) + Number.parseFloat(style.paddingRight)
      return element.clientWidth - (Number.isFinite(padding) ? padding : 0)
    }
    for (const element of [row, title, action]) widths.set(element, contentWidth(element))
    if ((widths.get(row) ?? 0) > 0) place(false)
    const observer = new ResizeObserver((entries) => {
      for (const entry of entries) widths.set(entry.target, entry.contentRect.width)
      frame ??= requestAnimationFrame(() => place(true))
    })
    for (const element of [row, title, action]) observer.observe(element)
    return () => {
      observer.disconnect()
      if (frame !== null) cancelAnimationFrame(frame)
    }
  }, [bar, sizer, end, titled])
  return placement
}
