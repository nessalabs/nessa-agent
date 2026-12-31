// @vitest-environment jsdom
import * as React from "react"
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"

import type { Conversation } from "../model"

vi.mock("../adapters/store/hooks", () => ({ useConversationDispatch: () => vi.fn() }))
vi.mock("../adapters/store/slice", () => ({ controlConversation: vi.fn() }))
vi.mock("@nessa-ui/react/composer-queue", () => ({
  ComposerQueue: ({ children }: { children: React.ReactNode }) => <ol>{children}</ol>,
  ComposerQueueItem: (item: { itemLabel: string; children: React.ReactNode }) => (
    <li aria-label={item.itemLabel}>{item.children}</li>
  ),
}))

const { ConversationQueue } = await import("./conversation-queue")

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

it("[APPCHATS-005|ui|sender-is-the-plugin] says a plugin wrote a waiting message", async () => {
  const message = { attachments: [], files: [], mode: "queued" }
  const conversation = {
    id: "conversation",
    remote: {
      queueComplete: true,
      pending: [
        { ...message, turnId: "mine", text: "Ship it" },
        { ...message, turnId: "theirs", text: "Sum it up", plugin: "week-helper" },
      ],
    },
  } as unknown as Conversation
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ConversationQueue
        conversation={conversation}
        gatewayAvailable
        onClose={() => {}}
        onReturnFocus={() => {}}
      />,
    ),
  )
  const shown = document.body.textContent
  expect(shown).toContain("Plugin: Sum it up")
  expect(document.querySelector('[aria-label="Plugin: Sum it up"]')).not.toBeNull()
  expect(shown).not.toContain("Plugin: Ship it")
  await act(async () => root.unmount())
})

it("[PANELSEND-005|ui|own-notes-do-not-wait] shows no queue for Nessa's own note to the agent", async () => {
  const note = { turnId: "note", text: "", attachments: [], files: [], mode: "queued" }
  const conversation = {
    id: "conversation",
    remote: { queueComplete: true, pending: [note] },
  } as unknown as Conversation
  const host = document.body.appendChild(document.createElement("div"))
  const root = createRoot(host)
  await act(async () =>
    root.render(
      <ConversationQueue
        conversation={conversation}
        gatewayAvailable
        onClose={() => {}}
        onReturnFocus={() => {}}
      />,
    ),
  )
  expect(host.innerHTML).toBe("")
  await act(async () => root.unmount())
})
