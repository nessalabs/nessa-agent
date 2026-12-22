// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { useAfterMenuCloses } from "./after-menu-closes"

let root: Root
let menu: ReturnType<typeof useAfterMenuCloses>

function Probe() {
  menu = useAfterMenuCloses()
  return null
}

const render = () => act(async () => root.render(<Probe />))
const closing = () => new Event("focus", { cancelable: true })

beforeEach(async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  root = createRoot(document.createElement("div"))
  await render()
})

afterEach(() => act(async () => root.unmount()))

it("runs the choice once, when the menu has closed, and keeps focus off the trigger", async () => {
  const action = vi.fn()
  menu.choose(action)()
  await render()
  expect(action).not.toHaveBeenCalled()
  const event = closing()
  menu.onCloseAutoFocus(event)
  expect(action).toHaveBeenCalledTimes(1)
  expect(event.defaultPrevented).toBe(true)
  const later = closing()
  menu.onCloseAutoFocus(later)
  expect(action).toHaveBeenCalledTimes(1)
  expect(later.defaultPrevented).toBe(false)
})

it("settles the choice when the menu is reopened before it has gone", () => {
  const action = vi.fn()
  menu.choose(action)()
  menu.onOpenChange(false)
  expect(action).not.toHaveBeenCalled()
  menu.onOpenChange(true)
  expect(action).toHaveBeenCalledTimes(1)
  const event = closing()
  menu.onCloseAutoFocus(event)
  expect(action).toHaveBeenCalledTimes(1)
  expect(event.defaultPrevented).toBe(false)
})
