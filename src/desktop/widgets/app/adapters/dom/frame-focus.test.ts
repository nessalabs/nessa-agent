// @vitest-environment jsdom
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { giveKeyboardBack, guardFrameFocus, type FrameFocusGuard } from "./frame-focus"

let frame: HTMLIFrameElement
let field: HTMLTextAreaElement
let guard: FrameFocusGuard
let stops: number
let taken: number
let returns: number

beforeEach(() => {
  vi.useFakeTimers()
  frame = document.createElement("iframe")
  field = document.createElement("textarea")
  document.body.append(field, frame)
  field.focus()
  stops = 0
  taken = 0
  returns = 0
  guard = guardFrameFocus(frame, {
    held: () => (taken += 1),
    returned: () => (returns += 1),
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
const press = (page: FrameFocusGuard) => {
  page.pressed()
  vi.advanceTimersByTime(150)
}
const lands = (element: Element | null) => {
  if (element instanceof HTMLElement) element.focus()
  else (document.activeElement as HTMLElement).blur()
  window.dispatchEvent(new Event("focus"))
}
const takeFocus = (time: number) => {
  frame.focus()
  guard.focused(time)
  vi.advanceTimersByTime(150)
  return document.activeElement === frame
}

it("[APPPANE-003|unit|typing-stays-in-the-chat] gives the keyboard back when the page takes it unasked", () => {
  expect(takeFocus(5_000)).toBe(false)
  expect(document.activeElement).toBe(field)
  expect(taken).toBe(0)

  press(guard)
  expect(document.activeElement).toBe(frame)
  field.focus()
  key("a", 6_100)
  frame.focus()
  guard.focused(6_200)
  vi.advanceTimersByTime(30)
  expect(document.activeElement).toBe(field)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] forgets a press once the person presses where nothing takes the keyboard", () => {
  press(guard)
  lands(null)
  expect(takeFocus(6_100)).toBe(false)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] gives the keyboard back to the page that had it, not to the chat", () => {
  const other = document.createElement("iframe")
  document.body.append(other)
  let otherTaken = 0
  let otherReturned = 0
  const beside = guardFrameFocus(other, {
    held: () => (otherTaken += 1),
    returned: () => (otherReturned += 1),
    keepsTaking: () => undefined,
  })
  press(guard)
  other.focus()
  press(beside)
  expect(otherTaken).toBe(1)

  expect(takeFocus(6_000)).toBe(false)
  expect(document.activeElement).toBe(other)
  expect(otherReturned).toBe(1)
  beside.focused(6_200)
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(other)

  other.addEventListener("blur", () => window.dispatchEvent(new Event("focus")), {
    once: true,
  })
  guard.focused(8_000)
  vi.advanceTimersByTime(150)
  beside.focused(8_200)
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(other)
  beside.end()
  other.remove()
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] forgets Tab once it has moved between the window's own fields", () => {
  const next = document.createElement("input")
  document.body.append(next)
  key("Tab", 6_000)
  next.focus()
  expect(takeFocus(6_300)).toBe(false)
  expect(document.activeElement).toBe(next)
  next.remove()
})

it("[APPPANE-003|unit|keyboard-taker-stopped] stops a page that keeps taking the keyboard, counting afresh once it is pressed", () => {
  takeFocus(5_000)
  takeFocus(5_100)
  press(guard)
  expect(stops).toBe(0)
  field.focus()
  takeFocus(7_000)
  takeFocus(7_100)
  expect(stops).toBe(0)
  takeFocus(7_200)
  expect(stops).toBe(1)
  expect(document.activeElement).toBe(field)
})

it("[APPPANE-003|unit|press-focuses-pane] lets a press in, heard before the focus moves, just after, or without it", () => {
  press(guard)
  expect(taken).toBe(1)
  expect(document.activeElement).toBe(frame)
  field.focus()

  frame.focus()
  guard.focused(8_000)
  vi.advanceTimersByTime(50)
  press(guard)
  vi.advanceTimersByTime(500)
  expect(taken).toBe(2)
  expect(stops).toBe(0)
  expect(document.activeElement).toBe(frame)
})

it("[APPPANE-003|unit|press-focuses-pane] gives the page back a press heard after its focus was refused", () => {
  expect(takeFocus(6_200)).toBe(false)
  press(guard)
  expect(document.activeElement).toBe(frame)
  expect(taken).toBe(1)
})

it("[APPPANE-003|unit|the-windows-key-leaves-the-page] returns to the page when Nessa closes what it opened over it", () => {
  press(guard)
  field.focus()
  const before = returns
  giveKeyboardBack(frame)
  expect(returns).toBe(before + 1)
  guard.focused(9_000)
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(frame)
  expect(stops).toBe(0)
})

it("lets Tab into the page", () => {
  key("Tab", 62_000)
  expect(takeFocus(62_010)).toBe(true)
  expect(taken).toBe(1)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] gives nothing for a Tab the window used itself, or for a word that the page has it", () => {
  const swallowed = new KeyboardEvent("keydown", {
    key: "Tab",
    bubbles: true,
    cancelable: true,
  })
  Object.defineProperty(swallowed, "timeStamp", { value: 6_000 })
  field.addEventListener("keydown", (event) => event.preventDefault(), { once: true })
  field.dispatchEvent(swallowed)
  expect(takeFocus(6_100)).toBe(false)

  key("Tab", 7_000)
  guard.focused(7_100)
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(field)
  expect(taken).toBe(0)
})

it("[APPPANE-003|unit|the-windows-key-leaves-the-page] holds the keyboard only once the page was let in", () => {
  frame.focus()
  guard.focused(5_000)
  expect(guard.holds()).toBe(false)
  guard.pressed()
  expect(guard.holds()).toBe(true)
  field.focus()
  expect(guard.holds()).toBe(false)
})

it("leaves nothing deciding once the page is gone", () => {
  frame.focus()
  guard.focused(5_000)
  guard.end()
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(frame)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] hears a page that took the keyboard while the window still names what had it", () => {
  guard.focused(5_000)
  let refocused = 0
  field.addEventListener("focus", () => (refocused += 1))
  vi.advanceTimersByTime(150)
  expect(refocused).toBe(1)
  expect(document.activeElement).toBe(field)
})

it("[APPPANE-003|unit|press-focuses-pane] leaves the field the press landed in alone", () => {
  guard.pressed()
  frame.focus()
  vi.advanceTimersByTime(150)
  expect(returns).toBe(0)
})

it("[APPPANE-003|unit|typing-stays-in-the-chat] gives the keyboard back when the page takes it straight after being pressed", () => {
  guard.pressed()
  frame.focus()
  vi.advanceTimersByTime(40)
  field.focus()
  frame.focus()
  guard.focused(6_050)
  vi.advanceTimersByTime(150)
  expect(document.activeElement).toBe(field)
})
