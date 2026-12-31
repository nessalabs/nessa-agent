// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  QUOTED_SELECTION_LIMITS,
  quotedComment,
  quotedMessageText,
  type QuotedSelection,
} from "../../conversation"
import { DictationProvider } from "../dictation"
import { sampleDictation } from "../../dictation/fixture/sample-dictation"
import { ComposerQuoteChips } from "./composer-quotes"
import QuoteCard from "./quote-card"

const mounted: { root: Root; host: HTMLElement }[] = []

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  HTMLElement.prototype.showPopover = function () {}
  HTMLElement.prototype.hidePopover = function () {}
})

afterEach(async () => {
  for (const { root, host } of mounted.splice(0)) {
    await act(async () => root.unmount())
    host.remove()
  }
  vi.unstubAllGlobals()
})

const bytes = (text: string) => new TextEncoder().encode(text).length

function atTheBound(): QuotedSelection[] {
  const others = [
    { id: "r", quote: "y".repeat(3000), comment: "" },
    { id: "s", quote: "z".repeat(3000), comment: "" },
  ]
  const held = (size: number) => [
    { id: "q", quote: "x".repeat(size), comment: "a" },
    ...others,
  ]
  const size =
    100 + QUOTED_SELECTION_LIMITS.messageBytes - bytes(quotedMessageText(held(100), ""))
  return held(size)
}

function Held({ start }: { start: QuotedSelection[] }) {
  const [held, setHeld] = useState(start)
  return (
    <ul>
      <ComposerQuoteChips
        quotes={{
          quotes: held,
          onEdit: (id, comment) =>
            setHeld((now) =>
              now.map((quote) =>
                quote.id === id
                  ? { ...quote, comment: quotedComment(now, id, comment) }
                  : quote,
              ),
            ),
          onRemove: () => {},
        }}
      />
    </ul>
  )
}

async function typeInCard(start: QuotedSelection[], text: string) {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  mounted.push({ root, host })
  await act(async () => root.render(<Held start={start} />))
  await act(async () =>
    host.querySelector<HTMLButtonElement>(".desktop-quote-chip")?.click(),
  )
  const field = host.querySelector<HTMLTextAreaElement>("[data-quote-card] textarea")
  if (!field) throw new Error("no comment field")
  const setValue = Object.getOwnPropertyDescriptor(
    HTMLTextAreaElement.prototype,
    "value",
  )?.set
  await act(async () => {
    setValue?.call(field, text)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  return {
    note: host.querySelector(".desktop-quote-card-full")?.textContent ?? "",
    kept: field.value,
  }
}

const roomy = [{ id: "q", quote: "the passage", comment: "a" }]

it("[QUOTE-002|test|quote-comment-edit-send] says the message has no room when the bound keeps the old comment, even for a same-length edit", async () => {
  const typed = await typeInCard(atTheBound(), "é")
  expect(typed.kept).toBe("a")
  expect(typed.note).toBe("This message has no room for a longer comment.")
})

it("[QUOTE-002|test|quote-comment-edit-send] says nothing when the store only clips a long comment to its own limit", async () => {
  const typed = await typeInCard(
    roomy,
    "w".repeat(QUOTED_SELECTION_LIMITS.commentBytes + 1),
  )
  expect(bytes(typed.kept)).toBe(QUOTED_SELECTION_LIMITS.commentBytes)
  expect(typed.kept.endsWith("…")).toBe(true)
  expect(typed.note).toBe("")
})

it("[QUOTE-002|test|quote-comment-edit-send] says nothing when the store takes the edit with its line breaks made plain", async () => {
  const typed = await typeInCard(roomy, "x\u2028y")
  expect(typed.kept).toBe("x\ny")
  expect(typed.note).toBe("")
})

it("[PAGEPOINT-004|test|speak-send-discard] an element's box offers the microphone, sending only once there are words, and a cross that discards", async () => {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  mounted.push({ root, host })
  const dictation = sampleDictation()
  const discarded = vi.fn()
  const closed = vi.fn()
  const draw = (comment: string) =>
    act(async () =>
      root.render(
        <DictationProvider dictation={dictation}>
          <QuoteCard
            passage={{ kind: "element", quote: "button “Save”", comment }}
            anchor={host}
            isNew
            onEdit={() => true}
            onRemove={discarded}
            onClose={closed}
          />
        </DictationProvider>,
      ),
    )
  const button = (name: string) =>
    host.querySelector<HTMLButtonElement>(`button[aria-label="${name}"]`)
  await draw("")
  expect(button("Speak")).not.toBeNull()
  expect(button("Add to message")).toBeNull()
  await draw("Make it blue")
  expect(button("Speak")).not.toBeNull()
  await act(async () => button("Add to message")?.click())
  expect(closed).toHaveBeenCalledOnce()
  expect(discarded).not.toHaveBeenCalled()
  await act(async () => button("Discard comment")?.click())
  expect(discarded).toHaveBeenCalledOnce()
})

it("[PAGEPOINT-004|test|chip-and-card] a picked element shows its picture and first line, and its card asks what should change", async () => {
  const quote = "button “Save changes”\nSelector: #save"
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  mounted.push({ root, host })
  await act(async () =>
    root.render(
      <ul>
        <ComposerQuoteChips
          quotes={{
            quotes: [{ id: "q", kind: "element", quote, comment: "", pictureId: "p" }],
            onEdit: () => {},
            onRemove: () => {},
          }}
          pictures={new Map([["p", "data:image/png;base64,AA=="]])}
        />
      </ul>,
    ),
  )
  const chip = host.querySelector<HTMLButtonElement>(".desktop-quote-chip")
  expect(chip?.getAttribute("aria-label")).toBe("Page element “button “Save changes””")
  expect(chip?.querySelector("img")?.src).toBe("data:image/png;base64,AA==")
  await act(async () => chip?.click())
  const card = host.querySelector('[role="dialog"][aria-label="Page element"]')
  expect(card?.querySelector("summary")?.textContent).toBe("button “Save changes”")
  expect(card?.querySelector("blockquote")?.textContent).toBe("Selector: #save")
  expect(card?.querySelector("textarea")?.placeholder).toBe("What should change?")
})
