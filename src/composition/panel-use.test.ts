import { expect, it, vi } from "vitest"

import { createMessageEdits } from "../conversation"
import type { AppStore } from "../store"
import { reportPanelUse } from "./panel-use"

it("[PANELAPP-012|test|words-not-sent-are-kept] tells the app at once and then only what changed", () => {
  const listeners = new Set<() => void>()
  let draft: unknown[] = []
  const store = {
    getState: () => ({
      conversation: { conversations: [{ id: "c1", turns: [], phase: "idle", draft }] },
    }),
    subscribe: (listener: () => void) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
  } as unknown as AppStore
  const type = (parts: unknown[]) => {
    draft = parts
    listeners.forEach((listener) => listener())
  }
  const tell = vi.fn(() => Promise.resolve())

  const tellAgain = reportPanelUse(store, createMessageEdits(), tell)
  type([{ type: "text", text: "Hi" }])
  type([{ type: "text", text: "Hi there" }])
  type([])
  tellAgain()

  expect(tell.mock.calls).toEqual([[false], [true], [false], [false]])
})
