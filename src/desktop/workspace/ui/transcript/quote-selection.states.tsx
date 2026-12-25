import { flow, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { desktop } from "../../../lightbox/window"

export default {
  title: "Transcript/Quote a selection",
  about:
    "Selecting words in a chat offers Comment; each commented quote rides the next message as a chip that opens to edit.",
  widths: [1280],
} satisfies Feature

async function selectReplyWords({ root, find, check }: PlayContext) {
  const prose = await find('[data-role="agent"] .workspace-message-body p')
  const text = [...prose.childNodes].find(
    (node): node is Text =>
      node.nodeType === Node.TEXT_NODE && (node.textContent ?? "").length > 24,
  )
  check("A reply has words to select", text !== undefined)
  if (!text) return
  const range = prose.ownerDocument.createRange()
  range.setStart(text, 0)
  range.setEnd(text, Math.min(48, text.length))
  const selection = prose.ownerDocument.getSelection()
  selection?.removeAllRanges()
  selection?.addRange(range)
  prose.dispatchEvent(new PointerEvent("pointerup", { bubbles: true }))
  await find("[data-quote-selection]")
  check(
    "The pill sits inside the transcript",
    !!root.querySelector(".workspace-transcript [data-quote-selection]"),
  )
}

export const QuoteASelection = flow(
  desktop(),
  {
    "Selected words in a reply": selectReplyWords,
    "Writing a comment in the pill": async ({ press, type }) => {
      await press("Comment")
      await type('[aria-label="Comment on the selection"]', "Why this order?")
    },
    "Quote on the next message": async ({ key, find, has, check, root }) => {
      await key("Enter", '[aria-label="Comment on the selection"]')
      await find(".desktop-quote-chip")
      check(
        "The pill goes once the quote is on the message",
        !has("[data-quote-selection]"),
      )
      check(
        "One chip for one quote",
        root.querySelectorAll(".desktop-quote-chip").length === 1,
      )
    },
    "Opened the quote to edit it": async ({ click, find, root, check }) => {
      await click(".desktop-quote-chip")
      await find("[data-quote-card]")
      check(
        "The card shows the comment to edit",
        (root.querySelector<HTMLTextAreaElement>("[data-quote-card] textarea")?.value ??
          "") === "Why this order?",
      )
    },
    "Sent with the quote": async ({ key, type, find, has, check }) => {
      await key("Escape", "[data-quote-card] textarea")
      await type(".desktop-composer [data-composer-field]", "Please explain.")
      await key("Enter", ".desktop-composer [data-composer-field]")
      await find(".desktop-sent-quotes .desktop-quote-chip")
      check("The composer lets the quote go", !has(".desktop-composer-quote"))
    },
  },
  { tags: ["QUOTE-004/pill-chip-card"] },
)
