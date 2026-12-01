// @vitest-environment jsdom
import { expect, it, vi } from "vitest"
import { browserViewport } from "./browser-viewport"

it("keeps a native child inside a scrolling host's client area", () => {
  const host = document.createElement("div")
  const slot = document.createElement("div")
  host.style.overflowX = "hidden"
  host.style.overflowY = "auto"
  host.append(slot)
  document.body.append(host)
  Object.defineProperties(host, {
    offsetWidth: { value: 200 },
    offsetHeight: { value: 130 },
    clientWidth: { value: 180 },
    clientHeight: { value: 100 },
    clientLeft: { value: 5 },
    clientTop: { value: 7 },
  })
  host.getBoundingClientRect = () => new DOMRect(8, 8, 200, 130)
  slot.getBoundingClientRect = () => new DOMRect(8, 8, 250, 150)
  const hit = vi.fn(() => slot)
  const previous = Object.getOwnPropertyDescriptor(document, "elementFromPoint")
  Object.defineProperty(document, "elementFromPoint", { configurable: true, value: hit })
  try {
    expect(browserViewport(slot)).toEqual({ left: 13, top: 15, width: 180, height: 100 })
    slot.getBoundingClientRect = () => new DOMRect(8, 150, 250, 150)
    expect(browserViewport(slot)).toBeNull()
  } finally {
    host.remove()
    if (previous) Object.defineProperty(document, "elementFromPoint", previous)
    else Reflect.deleteProperty(document, "elementFromPoint")
  }
})
