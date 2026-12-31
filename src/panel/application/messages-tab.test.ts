import { expect, it } from "vitest"

import {
  composerHidden,
  dropShowsDraft,
  keptTabId,
  keptTabOf,
  MESSAGES_TAB_ID,
  messagesAfter,
  stripOrder,
  tabClosed,
} from "./messages-tab"

it("puts an open Messages tab first, kept pages after the chats, and the update last (CHATVIEW-028)", () => {
  expect(stripOrder("open", ["a", "b"], ["p"], "nessa:update")).toEqual([
    MESSAGES_TAB_ID,
    "a",
    "b",
    keptTabId("p"),
    "nessa:update",
  ])
  expect(stripOrder("viewing", ["a"], [], null)).toEqual([MESSAGES_TAB_ID, "a"])
})

it("leaves a closed Messages tab out of the strip", () => {
  expect(stripOrder("closed", ["a", "b"], [], null)).toEqual(["a", "b"])
})

it("keeps the Messages tab in the strip when another tab is chosen", () => {
  expect(messagesAfter("viewing", "leave")).toBe("open")
  expect(messagesAfter("open", "leave")).toBe("open")
  expect(messagesAfter("closed", "leave")).toBe("closed")
})

it("shows the Messages tab from any state, and closes it from any state", () => {
  for (const state of ["closed", "open", "viewing"] as const) {
    expect(messagesAfter(state, "show")).toBe("viewing")
    expect(messagesAfter(state, "close")).toBe("closed")
  }
})

it("closes whichever tab is on screen: the update, the Messages list, or the conversation", () => {
  expect(tabClosed(true, "viewing", false)).toBe("update")
  expect(tabClosed(false, "viewing", false)).toBe("messages")
  expect(tabClosed(false, "open", false)).toBe("conversation")
  expect(tabClosed(false, "closed", false)).toBe("conversation")
})

it("hides the composer while the update or the Messages list is on screen", () => {
  expect(composerHidden(false, "viewing", false)).toBe(true)
  expect(composerHidden(true, "closed", false)).toBe(true)
  expect(composerHidden(false, "open", false)).toBe(false)
})

it("shows a dropped-into draft only when it is the active one under the Messages list", () => {
  expect(dropShowsDraft("viewing", false, "a", "a")).toBe(true)
  expect(dropShowsDraft("viewing", false, "b", "a")).toBe(false)
  expect(dropShowsDraft("open", false, "a", "a")).toBe(false)
})

it("puts a kept page over the chat, and the shortcut only leaves it (CHATVIEW-028)", () => {
  expect(tabClosed(false, "open", true)).toBe("kept-page")
  expect(composerHidden(false, "closed", true)).toBe(true)
  expect(dropShowsDraft("open", true, "a", "a")).toBe(true)
  expect(dropShowsDraft("open", true, "b", "a")).toBe(false)
  expect(keptTabOf(keptTabId("p"))).toBe("p")
  expect(keptTabOf(MESSAGES_TAB_ID)).toBeUndefined()
})
