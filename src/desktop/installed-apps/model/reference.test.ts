import { describe, expect, it } from "vitest"
import { shownFor, type ChatListing } from "./reference"

const listings: Readonly<Record<string, ChatListing>> = { mine: "listed", new: "unread" }
const listing = (id: string): ChatListing =>
  Object.hasOwn(listings, id) ? (listings[id] ?? "unlisted") : "unlisted"

describe("what the window shows for a reference (APPREF-001)", () => {
  it("[APPREF-001|test|own-chat-opens] shows a chat it lists", () => {
    expect(shownFor({ kind: "session", sessionId: "mine" }, listing)).toEqual({
      kind: "show",
      conversationId: "mine",
    })
  })

  it("[APPREF-001|test|asked-before-the-list] says to ask again for a chat not read yet, and not found for one it does not list", () => {
    for (const [conversationId, code] of [
      ["new", "unavailable"],
      ["gone", "not_found"],
      ["__proto__", "not_found"],
    ])
      expect(shownFor({ kind: "session", sessionId: conversationId }, listing)).toEqual({
        kind: "refused",
        code,
      })
  })

  it("[APPREF-001|test|unknown-kind-refused] refuses what is not a reference it knows", () => {
    for (const asked of [
      undefined,
      null,
      "mine",
      {},
      { kind: "session" },
      { kind: "session", sessionId: "" },
      { kind: "file", sessionId: "mine" },
    ])
      expect(shownFor(asked, listing)).toEqual({
        kind: "refused",
        code: "invalid_request",
      })
  })
})
