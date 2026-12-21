// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ComposerQuoteChips } from "./composer-quotes"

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

function Held({
  admits,
  keeps = (comment) => comment,
}: {
  admits: (comment: string) => boolean
  keeps?: (comment: string) => string
}) {
  const [comment, setComment] = useState("a")
  return (
    <ul>
      <ComposerQuoteChips
        quotes={{
          quotes: [{ id: "q", quote: "the passage", comment }],
          onEdit: (_id, next) => {
            if (admits(next)) setComment(keeps(next))
          },
          onRemove: () => {},
        }}
      />
    </ul>
  )
}

async function typeInCard(
  admits: (comment: string) => boolean,
  text: string,
  keeps?: (comment: string) => string,
) {
  const host = document.createElement("div")
  document.body.append(host)
  const root = createRoot(host)
  mounted.push({ root, host })
  await act(async () => root.render(<Held admits={admits} keeps={keeps} />))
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
  return host.querySelector(".desktop-quote-card-full")?.textContent ?? ""
}

it("[QUOTE-002|test|quote-comment-edit-send] says the message has no room when the store keeps the old comment, even for a same-length edit", async () => {
  expect(await typeInCard(() => false, "é")).toBe(
    "This message has no room for a longer comment.",
  )
})

it("[QUOTE-002|test|quote-comment-edit-send] says nothing when the store takes the edit", async () => {
  expect(await typeInCard(() => true, "é")).toBe("")
})

it("[QUOTE-002|test|quote-comment-edit-send] says nothing when the store takes the edit with its line breaks made plain", async () => {
  expect(
    await typeInCard(
      () => true,
      "x\u2028y",
      (comment) => comment.replace("\u2028", "\n"),
    ),
  ).toBe("")
})
