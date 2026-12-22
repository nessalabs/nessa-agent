// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { guardFrameFocus, type FrameFocusGuard } from "./frame-focus"

let frame: HTMLIFrameElement
let field: HTMLTextAreaElement
let guard: FrameFocusGuard
let stops: number
let taken: number

beforeEach(() => {
  vi.useFakeTimers()
  frame = document.createElement("iframe")
  field = document.createElement("textarea")
  document.body.append(field, frame)
  field.focus()
  stops = 0
  taken = 0
  guard = guardFrameFocus(frame, {
    held: () => (taken += 1),
    keepsTaking: () => (stops += 1),
  })
})

afterEach(() => {
  guard.end()
  vi.useRealTimers()
  frame.remove()
  field.remove()
})

const key = (name: string, time: number) => {
  const event = new KeyboardEvent("keydown", { key: name, bubbles: true })
  Object.defineProperty(event, "timeStamp", { value: time })
  field.dispatchEvent(event)
}
const takeFocus = (time: number) => {
  const before = taken
  frame.focus()
  guard.focused(time)
  vi.advanceTimersByTime(150)
  return taken > before
}

it("[APPPANE-003|unit|typing-stays-in-the-chat] gives the keyboard back when the page takes it unasked", () => {
  expect(takeFocus(5_000)).toBe(false)
  expect(document.activeElement).toBe(field)

  guard.pressed(6_000)
  expect(takeFocus(6_010)).toBe(true)
  field.focus()
  key("a", 6_100)
  frame.focus()
  guard.focused(6_200)
  vi.advanceTimersByTime(30)
  expect(document.activeElement).toBe(field)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] forgets a press in the page once the person presses elsewhere", () => {
  guard.pressed(6_000)
  field.dispatchEvent(new Event("pointerdown", { bubbles: true }))
  expect(takeFocus(6_100)).toBe(false)
})

it("[APPPANE-003|unit|keyboard-taker-stopped] stops a page that keeps taking the keyboard, counting afresh once it is pressed", () => {
  takeFocus(5_000)
  takeFocus(5_100)
  guard.pressed(6_000)
  expect(takeFocus(6_000)).toBe(true)
  expect(stops).toBe(0)
  field.focus()
  takeFocus(7_000)
  takeFocus(7_100)
  expect(stops).toBe(0)
  takeFocus(7_200)
  expect(stops).toBe(1)
  expect(document.activeElement).toBe(field)
})

it("[APPPANE-003|unit|press-focuses-pane] lets a press in, heard before the focus moves or just after", () => {
  guard.pressed(6_000)
  expect(takeFocus(6_005)).toBe(true)
  field.focus()

  frame.focus()
  guard.focused(8_000)
  vi.advanceTimersByTime(50)
  guard.pressed(8_050)
  expect(taken).toBe(2)
  vi.advanceTimersByTime(500)
  expect(document.activeElement).toBe(frame)

  guard.pressed(20_000)
  expect(taken).toBe(3)
})

it("lets Tab into the page", () => {
  key("Tab", 62_000)
  expect(takeFocus(62_010)).toBe(true)
})

it("gives the page back a press heard after its focus was refused", () => {
  key("a", 6_000)
  frame.focus()
  guard.focused(6_200)
  vi.advanceTimersByTime(30)
  expect(document.activeElement).toBe(field)
  guard.pressed(6_210)
  expect(document.activeElement).toBe(frame)
  expect(taken).toBe(1)
})
