import type { RowPoint } from "../../browser/model/bookmark-rows"

const threshold = 5
const edge = 56
const fastest = 14

export interface BookmarkDragPorts {
  readonly list: () => HTMLElement | null
  readonly rowHeight: number
  readonly step: number
  readonly level: number
  readonly onStart: () => void
  readonly onMove: (point: RowPoint | null) => void
  readonly onEnd: (dropped: boolean) => void
  readonly ghost: () => HTMLElement | null
}

export interface BookmarkDrag {
  readonly again: () => void
  readonly cancel: () => void
}

function pointIn(ports: BookmarkDragPorts, x: number, y: number, startX: number) {
  const list = ports.list()
  if (!list) return null
  const rect = list.getBoundingClientRect()
  if (x < rect.left - ports.step || x > rect.right + ports.step) return null
  const down = Math.max(0, y - rect.top) / ports.rowHeight
  const row = Math.floor(down)
  const level = ports.level + Math.round((x - startX) / ports.step)
  return { row, down: down - row, level }
}

function pulled(scroller: HTMLElement, y: number): number {
  const rect = scroller.getBoundingClientRect()
  const up = rect.top + edge - y
  const down = y - (rect.bottom - edge)
  if (up > 0) return -Math.min(up / edge, 1) * fastest
  if (down > 0) return Math.min(down / edge, 1) * fastest
  return 0
}

export function dragBookmark(
  event: React.PointerEvent<HTMLElement>,
  ports: BookmarkDragPorts,
): BookmarkDrag | null {
  if (event.button !== 0 || event.pointerType === "touch") return null
  const { clientX: startX, clientY: startY, pointerId, currentTarget: source } = event
  const scroller = source.closest<HTMLElement>(".project-chats-scroll")
  let moving = false
  let at = { x: startX, y: startY }
  let frame = 0
  const hold = (native: Event) => native.preventDefault()
  const place = () => {
    ports.ghost()?.style.setProperty("translate", `${at.x + 12}px ${at.y + 10}px`)
    const box = scroller?.getBoundingClientRect()
    const y = box ? Math.min(Math.max(at.y, box.top), box.bottom - 1) : at.y
    ports.onMove(pointIn(ports, at.x, y, startX))
  }
  const scroll = () => {
    frame = requestAnimationFrame(scroll)
    const pull = scroller ? pulled(scroller, at.y) : 0
    if (!scroller || pull === 0) return
    const before = scroller.scrollTop
    scroller.scrollTop += pull
    if (scroller.scrollTop !== before) place()
  }
  const release = (dropped: boolean, released = dropped) => {
    window.removeEventListener("pointermove", move)
    window.removeEventListener("pointerup", end)
    window.removeEventListener("pointercancel", cancel)
    window.removeEventListener("keydown", escape, true)
    window.removeEventListener("blur", away)
    window.removeEventListener("dragstart", hold, true)
    window.removeEventListener("selectstart", hold, true)
    cancelAnimationFrame(frame)
    if (!moving) return
    document.body.classList.remove("is-parking")
    const swallow = (click: MouseEvent) => {
      click.stopPropagation()
      click.preventDefault()
    }
    window.addEventListener("click", swallow, true)
    const heard = () =>
      setTimeout(() => window.removeEventListener("click", swallow, true))
    if (released) heard()
    else window.addEventListener("pointerup", heard, { capture: true, once: true })
    ports.onEnd(dropped)
  }
  const move = (native: PointerEvent) => {
    if (native.pointerId !== pointerId) return
    at = { x: native.clientX, y: native.clientY }
    if (!moving && Math.hypot(at.x - startX, at.y - startY) < threshold) return
    if (!moving) {
      moving = true
      document.body.classList.add("is-parking")
      ports.onStart()
      frame = requestAnimationFrame(scroll)
    }
    place()
  }
  const end = (native: PointerEvent) => {
    if (native.pointerId === pointerId) release(true)
  }
  const cancel = (native: PointerEvent) => {
    if (native.pointerId === pointerId) release(false)
  }
  const away = () => release(false)
  const escape = (native: KeyboardEvent) => {
    if (native.key !== "Escape" || !moving) return
    native.preventDefault()
    native.stopPropagation()
    release(false)
  }
  window.addEventListener("pointermove", move)
  window.addEventListener("pointerup", end)
  window.addEventListener("pointercancel", cancel)
  window.addEventListener("keydown", escape, true)
  window.addEventListener("blur", away)
  window.addEventListener("dragstart", hold, true)
  window.addEventListener("selectstart", hold, true)
  return { again: () => moving && place(), cancel: () => release(false) }
}
