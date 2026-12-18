import { overZone } from "./parked-drag"

export type RowDrop =
  | { readonly kind: "top"; readonly project: string }
  | { readonly kind: "park"; readonly project: string }
  | { readonly kind: "before"; readonly space: string | null }

const threshold = 5
const topBand = 64
const parkBand = 220

export function dropAt(space: string, x: number, y: number): RowDrop | null {
  const page = document.querySelector<HTMLElement>(".project-page[data-project]")
  const project = page?.getAttribute("data-project")
  if (page && project && project !== space) {
    const rect = page.getBoundingClientRect()
    if (x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.top + topBand)
      return x >= rect.right - parkBand
        ? { kind: "park", project }
        : { kind: "top", project }
  }
  if (!overZone("[data-recents-zone]", x, y)) return null
  const rows = [...document.querySelectorAll<HTMLElement>("[data-space]")]
  const next = rows.find((row) => {
    const rect = row.getBoundingClientRect()
    return y < rect.top + rect.height / 2
  })
  const before = next?.getAttribute("data-space") ?? null
  return before === space ? null : { kind: "before", space: before }
}

export function dragRow(
  event: React.PointerEvent<HTMLElement>,
  {
    space,
    label,
    onGhost,
    onDrop,
  }: {
    space: string
    label: string
    onGhost: (at: { x: number; y: number; drop: RowDrop | null } | null) => void
    onDrop: (drop: RowDrop) => void
  },
) {
  if (event.button !== 0) return
  if ((event.target as HTMLElement).closest(".desktop-icon-button") !== null) return
  const startX = event.clientX
  const startY = event.clientY
  const pointerId = event.pointerId
  const source = event.currentTarget
  let moving = false
  const hold = (native: Event) => native.preventDefault()
  let marked: string | null = null
  const mark = (drop: RowDrop | null) => {
    const kind = drop === null || drop.kind === "before" ? null : drop.kind
    if (kind === marked) return
    marked = kind
    for (const hint of document.querySelectorAll(".project-drop-hint")) hint.remove()
    if (drop === null || drop.kind === "before") return
    const page = document.querySelector<HTMLElement>(".project-page[data-project]")
    if (!page) return
    const hint = document.createElement("div")
    if (drop.kind === "top") {
      hint.className = "project-tab project-drop-hint project-drop-tab"
      hint.textContent = label
      const list = page.querySelector(".project-tabs-list")
      if (list) list.append(hint)
      else page.append(hint)
    } else {
      hint.className = "project-park-hint project-drop-hint project-drop-park"
      hint.textContent = "Park here"
      const add = page.querySelector(".project-tabs .issues-add")
      if (add?.parentElement) add.parentElement.insertBefore(hint, add)
      else page.append(hint)
    }
  }
  const release = () => {
    window.removeEventListener("pointermove", move)
    window.removeEventListener("pointerup", end)
    window.removeEventListener("pointercancel", cancel)
    window.removeEventListener("dragstart", hold, true)
    window.removeEventListener("selectstart", hold, true)
    document.body.classList.remove("is-parking")
    mark(null)
    onGhost(null)
  }
  const move = (at: PointerEvent) => {
    if (at.pointerId !== pointerId) return
    if (!moving && Math.hypot(at.clientX - startX, at.clientY - startY) < threshold)
      return
    moving = true
    document.body.classList.add("is-parking")
    const drop = dropAt(space, at.clientX, at.clientY)
    mark(drop)
    onGhost({ x: at.clientX, y: at.clientY, drop })
  }
  const end = (at: PointerEvent) => {
    if (at.pointerId !== pointerId) return
    const drop = moving ? dropAt(space, at.clientX, at.clientY) : null
    release()
    if (moving) {
      const swallow = (click: MouseEvent) => {
        click.stopPropagation()
        click.preventDefault()
      }
      source.addEventListener("click", swallow, { capture: true, once: true })
      setTimeout(() => source.removeEventListener("click", swallow, { capture: true }), 0)
    }
    if (drop) onDrop(drop)
  }
  const cancel = (at: PointerEvent) => {
    if (at.pointerId === pointerId) release()
  }
  window.addEventListener("pointermove", move)
  window.addEventListener("pointerup", end)
  window.addEventListener("pointercancel", cancel)
  window.addEventListener("dragstart", hold, true)
  window.addEventListener("selectstart", hold, true)
}
