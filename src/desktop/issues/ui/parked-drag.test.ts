// @vitest-environment jsdom
import type { PointerEvent as ReactPointerEvent } from "react"
import { afterEach, expect, it, vi } from "vitest"
import { coveringPanes } from "../../workspace/adapters/dom/split-panes-drag"
import { createParkDrag } from "./parked-drag"

afterEach(() => {
  document.body.replaceChildren()
})

const at = (type: string, x: number, y: number) =>
  Object.assign(new MouseEvent(type, { clientX: x, clientY: y, button: 0 }), {
    pointerId: 1,
  })

function carry() {
  const header = document.createElement("div")
  const zone = document.createElement("div")
  zone.setAttribute("data-park-zone", "")
  zone.getBoundingClientRect = () => new DOMRect(100, 0, 90, 32)
  document.body.append(header, zone)
  const drag = createParkDrag()
  const onDrop = vi.fn()
  header.addEventListener("pointerdown", (event) =>
    drag.dragToZone(event as unknown as ReactPointerEvent<HTMLElement>, {
      kind: "pane",
      label: "A chat",
      zone: "[data-park-zone]",
      onDrop,
    }),
  )
  header.dispatchEvent(at("pointerdown", 10, 10))
  window.dispatchEvent(at("pointermove", 120, 10))
  return { drag, onDrop }
}

it("[SPLITCHAT-005|unit|dropped-on-the-spot] parks what is let go over the parking spot", () => {
  const { drag, onDrop } = carry()
  expect(drag.current()).toMatchObject({ kind: "pane", over: true })
  expect(document.body.classList.contains("is-over-park")).toBe(true)
  window.dispatchEvent(at("pointerup", 120, 10))
  expect(onDrop).toHaveBeenCalledTimes(1)
  expect(document.body.className).toBe("")
})

it.each([
  ["Escape", () => new KeyboardEvent("keydown", { key: "Escape" })],
  ["the window losing focus", () => new Event("blur")],
])("[SPLITCHAT-005|unit|called-off] parks nothing after %s", (_what, event) => {
  const { drag, onDrop } = carry()
  window.dispatchEvent(event())
  expect(drag.current()).toEqual({ kind: "idle" })
  expect(document.body.className).toBe("")
  window.dispatchEvent(at("pointerup", 120, 10))
  expect(onDrop).not.toHaveBeenCalled()
})

it("[SPLITCHAT-005|unit|spot-before-the-first-move] keeps the split off the parking spot from the press on", () => {
  const root = document.createElement("div")
  const spot = document.createElement("div")
  spot.setAttribute("data-park-spot", "")
  root.append(spot)
  document.body.append(root)
  expect(coveringPanes(root)).toEqual([])
  const header = document.createElement("div")
  document.body.append(header)
  const drag = createParkDrag()
  header.addEventListener("pointerdown", (event) =>
    drag.dragToZone(event as unknown as ReactPointerEvent<HTMLElement>, {
      kind: "pane",
      label: "A chat",
      zone: "[data-park-zone]",
      onDrop: vi.fn(),
    }),
  )
  header.dispatchEvent(at("pointerdown", 10, 10))
  expect(coveringPanes(root)).toEqual([spot])
  window.dispatchEvent(at("pointerup", 10, 10))
  expect(coveringPanes(root)).toEqual([])
})
