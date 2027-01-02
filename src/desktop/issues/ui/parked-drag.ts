import { useSyncExternalStore } from "react"
import { marks } from "../../split-panes"

export type ParkDrag =
  | { readonly kind: "idle" }
  | {
      readonly kind: "tab" | "chip" | "pane"
      readonly label: string
      readonly x: number
      readonly y: number
      readonly over: boolean
      readonly reordering: boolean
      readonly carded: boolean
    }
  | {
      readonly kind: "landing"
      readonly label: string
      readonly x: number
      readonly y: number
      readonly toX: number
      readonly toY: number
    }

const inside = (rect: DOMRect, x: number, y: number) =>
  x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom

export function overZone(selector: string, x: number, y: number): boolean {
  return [...document.querySelectorAll<HTMLElement>(selector)].some((node) =>
    inside(node.getBoundingClientRect(), x, y),
  )
}

export type Press = Pick<PointerEvent, "button" | "clientX" | "clientY" | "pointerId"> & {
  readonly target: EventTarget | null
  readonly currentTarget: EventTarget | null
}

const threshold = 5
const landingMs = 320

export interface ParkDragOptions {
  kind: "tab" | "chip" | "pane"
  label: string
  zone: string
  onDrop: () => void
  onMove?: (x: number, y: number) => boolean
  landOn?: string
  elsewhere?: { readonly zone: string; readonly onDrop: () => void }
}

export interface ParkDragController {
  subscribe(listener: () => void): () => void
  current(): ParkDrag
  dragToZone(event: Press, options: ParkDragOptions): void
}

export function createParkDrag(): ParkDragController {
  let state: ParkDrag = { kind: "idle" }
  const listeners = new Set<() => void>()

  function set(next: ParkDrag) {
    state = next
    for (const listener of listeners) listener()
  }

  function subscribe(listener: () => void) {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  }

  function dragToZone(
    event: Press,
    { kind, label, zone, onDrop, onMove, landOn, elsewhere }: ParkDragOptions,
  ) {
    if (event.button !== 0) return
    if ((event.target as HTMLElement).closest("button") !== null && kind === "tab") return
    const startX = event.clientX
    const startY = event.clientY
    const source = event.currentTarget as HTMLElement
    const pointer = event.pointerId
    let moving = false
    const hold = (native: Event) => native.preventDefault()
    const release = () => {
      window.removeEventListener("pointermove", move)
      window.removeEventListener("pointerup", end)
      window.removeEventListener("pointercancel", cancel)
      window.removeEventListener("keydown", escape, true)
      window.removeEventListener("blur", stop)
      window.removeEventListener("dragstart", hold, true)
      window.removeEventListener("selectstart", hold, true)
      if (source.hasPointerCapture?.(pointer)) source.releasePointerCapture(pointer)
      document.body.classList.remove("may-park")
      document.body.classList.remove("is-parking")
      document.body.classList.remove("is-spinning-off")
      document.body.classList.remove("is-over-tabs")
      document.body.classList.remove("is-over-park")
    }
    const carded = () => source.hasAttribute(marks.carrying)
    const capture = () => {
      if (kind === "pane" || source.hasAttribute(marks.dragItem)) return
      try {
        source.setPointerCapture(pointer)
      } catch {
        return
      }
    }
    const move = (at: PointerEvent) => {
      if (at.pointerId !== pointer) return
      if (!moving && Math.hypot(at.clientX - startX, at.clientY - startY) < threshold)
        return
      if (!moving) capture()
      moving = true
      const over = overZone(zone, at.clientX, at.clientY)
      const away =
        !over &&
        elsewhere !== undefined &&
        overZone(elsewhere.zone, at.clientX, at.clientY)
      const reordering = !over && !away && onMove?.(at.clientX, at.clientY) === true
      document.body.classList.toggle("is-parking", !reordering && !away)
      document.body.classList.toggle("is-over-tabs", reordering)
      document.body.classList.toggle("is-over-park", over && kind !== "chip")
      document.body.classList.toggle("is-spinning-off", away)
      set({
        kind,
        label,
        x: at.clientX,
        y: at.clientY,
        over,
        reordering,
        carded: carded(),
      })
    }
    const end = (at: PointerEvent) => {
      if (at.pointerId !== pointer) return
      release()
      const dropped = moving && overZone(zone, at.clientX, at.clientY)
      const awayDrop =
        moving &&
        !dropped &&
        elsewhere !== undefined &&
        overZone(elsewhere.zone, at.clientX, at.clientY)
      const target = dropped ? document.querySelector<HTMLElement>(landOn ?? zone) : null
      if (target && kind !== "chip") {
        const rect = target.getBoundingClientRect()
        set({
          kind: "landing",
          label,
          x: at.clientX,
          y: at.clientY,
          toX: rect.left + rect.width / 2,
          toY: rect.top + rect.height / 2,
        })
        setTimeout(() => {
          if (state.kind === "landing") set({ kind: "idle" })
        }, landingMs)
      } else set({ kind: "idle" })
      if (moving) {
        const swallow = (click: MouseEvent) => {
          click.stopPropagation()
          click.preventDefault()
        }
        source.addEventListener("click", swallow, { capture: true, once: true })
        setTimeout(
          () => source.removeEventListener("click", swallow, { capture: true }),
          0,
        )
      }
      if (dropped) onDrop()
      else if (awayDrop) elsewhere?.onDrop()
    }
    const stop = () => {
      release()
      set({ kind: "idle" })
    }
    const cancel = (at: PointerEvent) => {
      if (at.pointerId === pointer) stop()
    }
    const escape = (key: KeyboardEvent) => {
      if (key.key === "Escape") stop()
    }
    if (kind !== "chip") document.body.classList.add("may-park")
    window.addEventListener("pointermove", move)
    window.addEventListener("pointerup", end)
    window.addEventListener("pointercancel", cancel)
    window.addEventListener("keydown", escape, true)
    window.addEventListener("blur", stop)
    window.addEventListener("dragstart", hold, true)
    window.addEventListener("selectstart", hold, true)
  }

  return { subscribe, current: () => state, dragToZone }
}

const parkDrag = createParkDrag()

export function useParkDrag(): ParkDrag {
  return useSyncExternalStore(parkDrag.subscribe, parkDrag.current, parkDrag.current)
}

export const dragToZone = parkDrag.dragToZone
