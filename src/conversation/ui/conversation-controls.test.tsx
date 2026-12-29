// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { act } from "react"
import { afterEach, beforeEach, expect, it, vi } from "vitest"

import type { AgentFeatures, Conversation } from "../model"
import { ConversationControls } from "./conversation-controls"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const agentFeatures: AgentFeatures = {
  permissionDenial: "unknown",
  nativeHookSuppression: "unknown",
  compactionReporting: "unsupported_not_implemented",
  modelSwitchReporting: "unsupported_not_implemented",
  permissionDeferral: "unsupported_not_implemented",
  elicitationForwarding: "unknown",
  preToolPolicy: "unsupported_not_implemented",
  policyEndTurn: "unsupported",
  policyCloseSession: "unsupported",
  incomingElicitation: "unsupported",
  nativeHooks: "off",
}

function plain(): Conversation {
  return {
    id: "conversation",
    title: "Countdown",
    phase: "idle",
    draft: [],
    turns: [],
    remote: {
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [{ id: "ask", name: "Ask", description: "Ask first." }],
      artifacts: [],
      notes: [],
      questions: [],
      running: true,
      reviewsWaiting: [],
      questionsWaiting: [],
      permissions: [],
      tools: [],
      pending: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: false,
        agentFeatures,
      },
      lifecycle: { phase: "attached" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  window.matchMedia = vi.fn().mockReturnValue({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })
  Element.prototype.animate = vi.fn(() => ({ cancel: vi.fn() })) as never
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

it("says when the published view left history out or has not confirmed it", async () => {
  const base = plain()
  const conversation: Conversation = {
    ...base,
    remote: base.remote && {
      ...base.remote,
      truncated: true,
      transcriptState: "stale",
    },
  }
  await act(async () => {
    root.render(<ConversationControls conversation={conversation} />)
  })
  const said = [...host.querySelectorAll("[role=status]")].map(
    (notice) => notice.textContent,
  )
  expect(said).toEqual([
    "Some conversation content is not shown.",
    "Conversation history is not confirmed. Recent activity may be missing.",
  ])
})
