import { expect, it } from "vitest"
import {
  contentMessage,
  contentQuotes,
  quoteContent,
  textContent,
  writtenContent,
  type MessageContent,
} from "../../model"
import { emptyLocalTabs, type LocalTabs } from "../local-tabs"
import { addQuote, commentOnQuote, quoteRefusal, removeQuote } from "./draft-quotes"
import { beginSend, declineReason, draftMessage } from "./send-draft"
import { moveDraftAside } from "./send-aside"
import { addWordsToDraft, setDraft } from "./set-draft"

const id = "c0"
const at = (tabs: LocalTabs, index: number) => {
  const item = tabs.conversations[index]
  if (!item) throw new Error(`no chat ${index}`)
  return item
}
const quoted = (tabs = emptyLocalTabs(), quote = "the cache", comment = "is it safe?") =>
  addQuote(tabs, { id, quote, comment })
const quotesOf = (tabs: LocalTabs) =>
  contentQuotes(at(tabs, 0).draft).map(({ quote, comment }) => [quote, comment])
const WRITTEN = "<chat-quote>\n> the cache\n\nis it safe?\n</chat-quote>\n\ncheck"

it("[QUOTE-005|test|draft-keeps-quotes] typing leaves the quotes on the message", () => {
  const typed = setDraft(quoted(), { id, draft: textContent("check") })
  expect(quotesOf(typed)).toEqual([["the cache", "is it safe?"]])
  expect(contentMessage(at(typed, 0).draft)).toBe(WRITTEN)
  const spoken = addWordsToDraft(typed, { id, words: "now" })
  expect(quotesOf(spoken)).toEqual([["the cache", "is it safe?"]])
})

it("[QUOTE-005|test|draft-keeps-quotes] edits and removes one quote by its id", () => {
  const two = quoted(quoted(), "the disk", "")
  const [first, second] = contentQuotes(at(two, 0).draft)
  if (!first || !second) throw new Error("two quotes are held")
  expect(first.id).not.toBe(second.id)
  const edited = commentOnQuote(two, { id, quoteId: second.id, comment: "why?" })
  expect(quotesOf(edited)).toEqual([
    ["the cache", "is it safe?"],
    ["the disk", "why?"],
  ])
  expect(quotesOf(removeQuote(edited, { id, quoteId: first.id }))).toEqual([
    ["the disk", "why?"],
  ])
  expect(commentOnQuote(two, { id, quoteId: "gone", comment: "x" })).toBe(two)
})

it("[QUOTE-005|test|draft-keeps-quotes] refuses a ninth quote and an empty one", () => {
  let tabs = emptyLocalTabs()
  for (let index = 0; index < 8; index += 1) tabs = quoted(tabs, `line ${index}`)
  expect(quoteRefusal(at(tabs, 0), { quote: "one more", comment: "" })).toBe("too-many")
  expect(quoted(tabs, "one more")).toBe(tabs)
  expect(quoted(tabs, "   ")).toBe(tabs)
})

it("[QUOTE-005|test|sends-with-quotes] a quote goes with the words, or alone", () => {
  const tabs = quoted()
  const alone = draftMessage(at(tabs, 0), textContent(""))
  expect(declineReason(at(tabs, 0), { content: alone }, true)).toBeNull()
  const content = draftMessage(at(tabs, 0), textContent("check"))
  expect(contentMessage(content)).toBe(WRITTEN)
  const sent = beginSend(tabs, {
    conversationId: id,
    executionId: "e1",
    actionId: "a1",
    mode: "queued",
    content,
  })
  const late = quoted(tabs, "added while it was sent")
  expect(
    beginSend(late, {
      conversationId: id,
      executionId: "e1",
      actionId: "a1",
      mode: "queued",
      content,
    }),
  ).toBe(late)
  expect(at(sent, 0).draft).toEqual([])
  const turn = at(sent, 0).turns[0]
  if (turn?.from !== "user") throw new Error("the message is shown")
  expect(contentQuotes(turn.content)).toHaveLength(1)
})

it("[QUOTE-005|test|sends-with-quotes] a new tab takes the quotes along", () => {
  const moved = moveDraftAside(quoted(), { id, content: textContent("check") })
  expect(at(moved, 0).draft).toEqual([])
  expect(contentMessage(at(moved, 1).draft)).toBe(WRITTEN)
})

it("[QUOTE-005|test|written-once] a received message reads back and is sent as it was", () => {
  const read = writtenContent(WRITTEN)
  expect(read).toEqual([
    ...quoteContent([{ quote: "the cache", comment: "is it safe?" }]),
    ...textContent("check"),
  ] satisfies MessageContent)
  expect(contentMessage(read)).toBe(WRITTEN)
  expect(contentMessage(textContent("<chat-quote>\nhello"))).toBe("\\<chat-quote>\nhello")
  expect(contentMessage(writtenContent("\\<chat-quote>\nhello"))).toBe(
    "\\<chat-quote>\nhello",
  )
  expect(contentMessage(textContent("  kept as typed "))).toBe("  kept as typed ")
  const opened = "<chat-quote>\nhello  "
  expect(contentMessage(textContent(opened))).toBe(`\\${opened}`)
  expect(contentMessage(writtenContent(`\\${opened}`))).toBe(`\\${opened}`)
  expect(contentMessage(textContent(`  ${opened}`))).toBe(`  ${opened}`)
  expect(writtenContent("plain")).toEqual(textContent("plain"))
})
