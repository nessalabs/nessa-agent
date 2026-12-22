// @vitest-environment jsdom
import { expect, it, vi } from "vitest"
import { browserPlace, browserViewport } from "./browser-viewport"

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

it("[LINKPOP-003|unit|stacking] is covered by what is over it, never by what its own dialog covers", () => {
  const full = () => new DOMRect(0, 0, 300, 200)
  const box = (role: string, before?: Element) => {
    const element = document.createElement("div")
    element.setAttribute("role", role)
    element.getBoundingClientRect = full
    document.body.insertBefore(element, before ?? null)
    return element
  }
  const popUp = box("dialog")
  const slot = document.createElement("div")
  slot.getBoundingClientRect = full
  popUp.append(slot)
  const under = box("listbox", popUp)
  const previous = Object.getOwnPropertyDescriptor(document, "elementFromPoint")
  Object.defineProperty(document, "elementFromPoint", {
    configurable: true,
    value: () => slot,
  })
  try {
    expect(browserPlace(slot).kind).toBe("shown")
    const menu = box("menu")
    expect(browserPlace(slot)).toEqual({ kind: "overlay", over: [menu] })
    menu.remove()
    document.body.append(slot)
    expect(browserPlace(slot)).toEqual({ kind: "overlay", over: [under, popUp] })
    under.remove()
    popUp.remove()
    const shield = document.createElement("div")
    shield.className = "split-panes-shield"
    shield.getBoundingClientRect = full
    document.body.append(shield)
    expect(browserPlace(slot)).toEqual({ kind: "overlay", over: [shield] })
  } finally {
    document.body.replaceChildren()
    if (previous) Object.defineProperty(document, "elementFromPoint", previous)
    else Reflect.deleteProperty(document, "elementFromPoint")
  }
})
