// @vitest-environment jsdom
import { act, useRef } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { loadQuotePill, QuoteSelection } from "./quote-selection"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root
let reported: ReturnType<typeof vi.spyOn>
const measured = Object.getOwnPropertyDescriptor(Range.prototype, "getBoundingClientRect")

beforeEach(() => {
  Object.defineProperty(Range.prototype, "getBoundingClientRect", {
    configurable: true,
    value: () => new DOMRect(20, 80, 60, 16),
  })
  reported = vi.spyOn(console, "error").mockImplementation(() => {})
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  host.remove()
  reported.mockRestore()
  if (measured) Object.defineProperty(Range.prototype, "getBoundingClientRect", measured)
  else Reflect.deleteProperty(Range.prototype, "getBoundingClientRect")
})

function Chat({ load }: { load: typeof loadQuotePill }) {
  const surface = useRef<HTMLDivElement>(null)
  return (
    <div ref={surface}>
      <p>words to talk about</p>
      <QuoteSelection surface={surface} onQuote={() => null} load={load} />
    </div>
  )
}

const failure = () => host.querySelector("[data-quote-failed]")
const button = (label: string) =>
  [...host.querySelectorAll("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === label,
  )

async function select() {
  const words = host.querySelector("p") as HTMLElement
  await act(async () => {
    document.getSelection()?.selectAllChildren(words)
    words.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }))
  })
}

it("[QUOTE-004|test|keyboard-pill-is-still] only a pill opened with the pointer animates in", async () => {
  await act(async () => root.render(<Chat load={loadQuotePill} />))
  const still = () =>
    host.querySelector("[data-quote-selection]")?.hasAttribute("data-by-keyboard")
  await select()
  await vi.waitFor(() => expect(still()).toBe(false))
  await act(async () => {
    host
      .querySelector("p")
      ?.dispatchEvent(new KeyboardEvent("keyup", { key: "ArrowRight", bubbles: true }))
  })
  expect(still()).toBe(true)
})

async function openFailing(load: typeof loadQuotePill) {
  await act(async () => root.render(<Chat load={load} />))
  await select()
  await vi.waitFor(() => expect(failure()).not.toBeNull())
}

const failsOnce = () =>
  vi.fn(loadQuotePill).mockRejectedValueOnce(new Error("the file is gone"))

it("[QUOTE-005|test|pill-failure-retries] a pill that did not load leaves the chat up and opens on Try again", async () => {
  await openFailing(failsOnce())
  expect(host.textContent).toContain("words to talk about")
  expect(failure()?.textContent).toContain("Couldn’t open Comment")
  await act(async () => button("Try again")?.click())
  await vi.waitFor(() => expect(button("Comment")).toBeDefined())
  expect(failure()).toBeNull()
})

it("[QUOTE-005|test|pill-failure-closes] a failed pill closes, and the next selection loads it afresh", async () => {
  await openFailing(failsOnce())
  await act(async () => button("Close")?.click())
  expect(failure()).toBeNull()
  expect(host.textContent).toContain("words to talk about")
  await select()
  await vi.waitFor(() => expect(button("Comment")).toBeDefined())
  expect(failure()).toBeNull()
})
