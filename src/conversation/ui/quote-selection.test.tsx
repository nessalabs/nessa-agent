// @vitest-environment jsdom
import { act, useRef } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { sampleDictation } from "../../dictation/fixture/sample-dictation"
import {
  DictationProvider,
  type WindowDictation,
} from "../../dictation/ui/dictation-context"
import { loadReplyPill, QuoteSelection } from "./quote-selection"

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
  sent.mockReset().mockReturnValue(null)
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

const sent = vi.fn<(passage: { quote: string; comment: string }) => null | "not-sent">()

function Chat({ load }: { load: typeof loadReplyPill }) {
  const surface = useRef<HTMLDivElement>(null)
  return (
    <div ref={surface}>
      <p>words to talk about</p>
      <QuoteSelection surface={surface} onReply={sent} load={load} />
    </div>
  )
}

const failure = () => host.querySelector("[data-quote-failed]")
const button = (label: string) =>
  [...host.querySelectorAll("button")].find(
    (each) => (each.getAttribute("aria-label") ?? each.textContent) === label,
  )

const field = () => host.querySelector<HTMLInputElement>('[aria-label="Write a reply"]')

async function type(text: string) {
  const input = field()
  if (!input) throw new Error("the reply field is open")
  await act(async () => {
    input.focus()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      text,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const press = (target: Element | null, key: string, more: KeyboardEventInit = {}) =>
  act(async () => {
    target?.dispatchEvent(
      new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true, ...more }),
    )
  })

async function select() {
  const words = host.querySelector("p") as HTMLElement
  await act(async () => {
    document.getSelection()?.selectAllChildren(words)
    words.dispatchEvent(new MouseEvent("pointerup", { bubbles: true }))
  })
}

it("[QUOTE-004|test|keyboard-pill-is-still] only a pill opened with the pointer animates in", async () => {
  await act(async () => root.render(<Chat load={loadReplyPill} />))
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

async function openFailing(load: typeof loadReplyPill) {
  await act(async () => root.render(<Chat load={load} />))
  await select()
  await vi.waitFor(() => expect(failure()).not.toBeNull())
}

const failsOnce = () =>
  vi.fn(loadReplyPill).mockRejectedValueOnce(new Error("the file is gone"))

it("[QUOTE-005|test|pill-failure-retries] a pill that did not load leaves the chat up and opens on Try again", async () => {
  await openFailing(failsOnce())
  expect(host.textContent).toContain("words to talk about")
  expect(failure()?.textContent).toContain("Couldn’t open the reply")
  await act(async () => button("Try again")?.click())
  await vi.waitFor(() => expect(field()).not.toBeNull())
  expect(failure()).toBeNull()
})

it("[QUOTE-005|test|pill-failure-closes] a failed pill closes, and the next selection loads it afresh", async () => {
  await openFailing(failsOnce())
  await act(async () => button("Close")?.click())
  expect(failure()).toBeNull()
  expect(host.textContent).toContain("words to talk about")
  await select()
  await vi.waitFor(() => expect(field()).not.toBeNull())
  expect(failure()).toBeNull()
})

async function opened(dictation?: WindowDictation) {
  await act(async () =>
    root.render(
      <DictationProvider dictation={dictation}>
        <Chat load={loadReplyPill} />
      </DictationProvider>,
    ),
  )
  await select()
  await vi.waitFor(() => expect(field()).not.toBeNull())
}

it("[QUOTE-005|test|reply-opens-at-once] the reply field opens by itself and leaves the words selected", async () => {
  await opened()
  expect(button("Comment")).toBeUndefined()
  expect(button("Speak")).toBeUndefined()
  expect(document.activeElement).toBe(document.body)
  expect(document.getSelection()?.toString()).toBe("words to talk about")
  await press(document.body, "c", { metaKey: true })
  expect(document.activeElement).toBe(document.body)
  await press(document.body, "h")
  expect(document.activeElement).toBe(field())
})

it("[QUOTE-005|test|reply-sends-on-return] Return sends the reply with its words and closes the field", async () => {
  await opened()
  await type("  ")
  await press(field(), "Enter")
  expect(sent).not.toHaveBeenCalled()
  await type("is that so? ")
  await press(field(), "Enter", { isComposing: true })
  await press(field(), "Enter", { keyCode: 229 })
  expect(sent).not.toHaveBeenCalled()
  await press(field(), "Enter")
  expect(sent.mock.calls).toEqual([
    [{ quote: "words to talk about", comment: "is that so?" }],
  ])
  expect(field()).toBeNull()
})

it("[QUOTE-005|test|unsent-reply-stays] a reply that cannot go stays in the field", async () => {
  sent.mockReturnValue("not-sent")
  await opened()
  await type("is that so?")
  await press(field(), "Enter")
  expect(field()?.value).toBe("is that so?")
  await press(field(), "Escape")
  expect(field()).toBeNull()
})

it("[DICTATE-005|test|speaks-into-a-panel-reply] spoken words land in the reply, and Return sends them next", async () => {
  await opened(sampleDictation({ says: "Is it safe?" }))
  await vi.waitFor(() => expect(button("Speak")).toBeDefined())
  await act(async () => button("Speak")?.click())
  await vi.waitFor(() => expect(button("Done speaking")).toBeDefined())
  await vi.waitFor(() => expect(field()?.value).toContain("Is it safe?"))
  expect(button("Send reply")).toBeUndefined()
  await press(field(), "Enter")
  await vi.waitFor(() => expect(button("Speak")).toBeDefined())
  expect(sent).not.toHaveBeenCalled()
  expect(field()?.value).toBe("Is it safe?")
  await press(field(), "Enter")
  expect(sent.mock.calls[0]?.[0].comment).toBe("Is it safe?")
})

it("[QUOTE-005|test|long-words-clipped] a long selection is sent within the length a quote may have", async () => {
  await act(async () => root.render(<Chat load={loadReplyPill} />))
  const words = host.querySelector("p")
  if (words) words.textContent = "long ".repeat(12_000)
  await select()
  await vi.waitFor(() => expect(field()).not.toBeNull())
  await type("why?")
  await press(field(), "Enter")
  const quote = sent.mock.lastCall?.[0].quote ?? ""
  expect(quote).toMatch(/^long .*…$/)
  expect(new TextEncoder().encode(quote).length).toBeLessThanOrEqual(4_000)
})
