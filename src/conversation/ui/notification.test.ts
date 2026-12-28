import { describe, expect, it } from "vitest"
import { conversation, type AgentFeatures, type UserTurn } from "../model"
import { conversationNotice } from "./notification"

const agentFeatures: AgentFeatures = {
  permissionDenial: "unknown",
  nativeHookSuppression: "unknown",
  nativeHooks: "off",
  compactionReporting: "unsupported_not_implemented",
  modelSwitchReporting: "unsupported_not_implemented",
  permissionDeferral: "unsupported_not_implemented",
  elicitationForwarding: "unknown",
  preToolPolicy: "unsupported_not_implemented",
  policyEndTurn: "unsupported",
  policyCloseSession: "unsupported",
  incomingElicitation: "unsupported",
}

it("shows a late bounded startup failure from the replacement view", () => {
  const value = conversation("tab")
  value.remote = {
    artifacts: [],
    notes: [],
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
    approvalModes: [
      { id: "ask", name: "Provider asks", description: "Provider asks where required." },
    ],
    questions: [],
    running: false,
    reviewsWaiting: [],
    questionsWaiting: [],
    permissions: [],
    tools: [],
    pending: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: false,
      permissions: false,
      imageInput: false,
      agentFeatures,
    },
    lifecycle: {
      phase: "failed",
      failure: { code: "provider", message: "The configured agent did not start." },
    },
    queueComplete: true,
    transcriptState: "complete",
    truncated: false,
  }
  expect(conversationNotice(value)).toEqual({
    title: "Agent could not start",
    description: "The configured agent did not start.",
    retry: { kind: "refresh" },
  })
})

it("shows late mandatory lifecycle evidence failure after attachment succeeds", () => {
  const value = conversation("tab")
  value.remote = {
    artifacts: [],
    notes: [],
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "ask",
    approvalModes: [
      { id: "ask", name: "Provider asks", description: "Provider asks where required." },
    ],
    questions: [],
    running: false,
    reviewsWaiting: [],
    questionsWaiting: [],
    permissions: [],
    tools: [],
    pending: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: false,
      permissions: false,
      imageInput: false,
      agentFeatures,
    },
    lifecycle: {
      phase: "attached",
      evidenceFailure: {
        code: "audit",
        message: "Attachment audit was not acknowledged.",
      },
    },
    queueComplete: true,
    transcriptState: "complete",
    truncated: false,
  }
  expect(conversationNotice(value)).toEqual({
    title: "Agent lifecycle record failed",
    description: "Attachment audit was not acknowledged.",
    retry: { kind: "refresh" },
  })
})

describe("conversation notification", () => {
  it("keeps uncertain admission retry tied to its original execution", () => {
    const value = conversation("tab")
    value.error = "Not connected"
    value.readError = "unavailable"
    value.turns = [
      {
        id: "turn",
        from: "user",
        content: [],
        receipt: "unknown",
        turnId: "execution",
        actionId: "original",
      },
    ]
    expect(conversationNotice(value)?.retry).toEqual({
      kind: "submission",
      executionId: "execution",
    })
    expect(conversationNotice(value)?.title).toBe("Delivery unknown")
    expect(value.turns[0]).toMatchObject({ actionId: "original", receipt: "unknown" })
  })
  it("offers refresh rather than replaying an uncertain control action", () => {
    const value = conversation("tab")
    value.error = "Close acknowledgement lost"
    expect(conversationNotice(value)?.retry).toEqual({ kind: "refresh" })
  })
  it("retries the preserved draft only for a known failed admission", () => {
    const value = conversation("tab")
    value.error = "offline"
    value.errorTurn = "turn"
    value.draft = [{ type: "text", text: "draft" }]
    value.turns = [
      { id: "turn", from: "user", content: [], receipt: "failed", error: "offline" },
    ]
    expect(conversationNotice(value)).toMatchObject({
      title: "Error sending",
      retry: { kind: "draft" },
    })
  })
  const refused = (id: string, error: string): UserTurn => ({
    id,
    from: "user",
    content: [],
    receipt: "failed",
    error,
  })
  it("offers the refusal that set the conversation's error", () => {
    const value = conversation("tab")
    value.error = "busy"
    value.errorTurn = "newer"
    value.turns = [refused("older", "offline"), refused("newer", "busy")]
    expect(conversationNotice(value)?.retry).toEqual({ kind: "draft", turnId: "newer" })
  })
  it("still offers an older refused turn after a newer one was retried", () => {
    const value = conversation("tab")
    value.turns = [
      refused("older", "offline"),
      { id: "newer", from: "user", content: [], receipt: "accepted" },
    ]
    expect(conversationNotice(value)).toEqual({
      title: "Error sending",
      description: "offline",
      retry: { kind: "draft", turnId: "older" },
    })
  })
  it("lets a control that failed after a refusal hold the notice", () => {
    const value = conversation("tab")
    value.error = "Close failed"
    value.turns = [refused("older", "offline")]
    expect(conversationNotice(value)).toMatchObject({
      title: "Conversation needs attention",
      description: "Close failed",
      retry: { kind: "refresh" },
    })
  })
  it("lets a control that failed in the same words as a refusal hold the notice", () => {
    const value = conversation("tab")
    value.error = "offline"
    value.turns = [refused("older", "offline")]
    expect(conversationNotice(value)).toMatchObject({
      title: "Conversation needs attention",
      description: "offline",
      retry: { kind: "refresh" },
    })
  })
  it("says the agent was still starting when the gateway rejected the send", () => {
    const value = conversation("tab")
    value.error = "The agent was still starting and ran out of time, so nothing was sent."
    value.failure = "agent-startup-deadline"
    value.errorTurn = "turn"
    value.draft = [{ type: "text", text: "draft" }]
    value.turns = [
      {
        id: "turn",
        from: "user",
        content: [],
        receipt: "failed",
        error: value.error,
      },
    ]
    const notice = conversationNotice(value)
    expect(notice).toMatchObject({
      title: "Error sending",
      retry: { kind: "draft" },
    })
    expect(notice?.description).toContain(value.error)
  })
  it("says the same for a control that found the agent still starting", () => {
    const value = conversation("tab")
    value.error = "The agent was still starting and ran out of time."
    value.failure = "agent-startup-deadline"
    expect(conversationNotice(value)).toEqual({
      title: "Agent was still starting",
      description: value.error,
      retry: { kind: "refresh" },
    })
  })
  it("says a control failed in its own words without claiming the agent was starting", () => {
    const value = conversation("tab")
    value.error =
      "The conversation stopped, but the gateway could not release the images it had stored for it."
    value.failure = "attachment-cleanup-unavailable"
    expect(conversationNotice(value)).toEqual({
      title: "Conversation needs attention",
      description: value.error,
      retry: { kind: "refresh" },
    })
  })
  it("explains a configuration mismatch without offering an ineffective retry", () => {
    const value = conversation("tab")
    value.readError = "configuration-changed"
    expect(conversationNotice(value)).toEqual({
      title: "Conversation setup changed",
      description: "This chat uses an older setup. Start a new chat.",
      retry: null,
    })
  })
  it("promises no recovery for a gateway that may never serve this conversation again", () => {
    const value = conversation("tab")
    value.readError = "unavailable"
    const notice = conversationNotice(value)
    expect(notice?.description).not.toMatch(/catch(es)? up|in a moment|shortly|soon/)
    expect(notice?.description).toContain("Retrying.")
  })
  it("says only that the view is stale when the read failed for a reason it cannot name", () => {
    const value = conversation("tab")
    value.readError = "unavailable"
    const notice = conversationNotice(value)
    expect(notice).toMatchObject({
      title: "Conversation not refreshed",
      retry: { kind: "refresh" },
    })
    expect(notice?.description).toBe("This chat may be out of date. Retrying.")
  })
  it("lets a command somebody asked for outrank a read that failed behind it", () => {
    const value = conversation("tab")
    value.error = "The gateway would not take this action, so nothing was done."
    value.failure = "invalid-request"
    value.readError = "unavailable"
    expect(conversationNotice(value)).toEqual({
      title: "Conversation needs attention",
      description: value.error,
      retry: { kind: "refresh" },
    })
  })
  it("tells somebody whose saved conversation cannot be read, whatever else failed", () => {
    const alone = conversation("tab")
    alone.readError = "state-unreadable"
    const beside = conversation("tab")
    beside.readError = "state-unreadable"
    beside.error = "Nessa cannot read this conversation's saved state."
    beside.failure = "conversation-state-unreadable"
    const withAnUnsentDraft = conversation("tab")
    withAnUnsentDraft.readError = "state-unreadable"
    withAnUnsentDraft.error = "offline"
    withAnUnsentDraft.draft = [{ type: "text", text: "draft" }]
    withAnUnsentDraft.turns = [
      { id: "turn", from: "user", content: [], receipt: "failed", error: "offline" },
    ]
    for (const value of [alone, beside, withAnUnsentDraft])
      expect(conversationNotice(value)).toEqual({
        title: "Conversation cannot be read",
        description: "This chat can't be opened. Start a new chat.",
        retry: null,
      })
  })
  it("says a deleted conversation is gone, above any command, with nothing to press", () => {
    const beside = conversation("tab")
    beside.readError = "deleted"
    beside.error = "This conversation was deleted, so the message was not sent."
    beside.failure = "conversation-deleted"
    expect(conversationNotice(beside)).toEqual({
      title: "Conversation deleted",
      description: "This chat was deleted. Your draft is still here to copy.",
      retry: null,
    })
  })
  it("offers no action for any read failure the gateway will not answer differently", () => {
    for (const reason of ["configuration-changed", "state-unreadable"] as const) {
      const value = conversation("tab")
      value.readError = reason
      value.error = "something else also failed"
      const notice = conversationNotice(value)
      expect(notice?.retry, reason).toBeNull()
      expect(notice?.description, reason).toMatch(/[Ss]tart a new chat/)
    }
  })
  it("lets a conversation the gateway will not serve again outrank every other notice", () => {
    const lostAcknowledgement = conversation("tab")
    lostAcknowledgement.error = "Close acknowledgement lost"
    lostAcknowledgement.readError = "configuration-changed"
    const unsentDraft = conversation("tab")
    unsentDraft.error = "offline"
    unsentDraft.draft = [{ type: "text", text: "draft" }]
    unsentDraft.turns = [
      { id: "turn", from: "user", content: [], receipt: "failed", error: "offline" },
    ]
    unsentDraft.readError = "configuration-changed"
    const unknownDelivery = conversation("tab")
    unknownDelivery.turns = [
      {
        id: "turn",
        from: "user",
        content: [],
        receipt: "unknown",
        turnId: "execution",
      },
    ]
    unknownDelivery.readError = "configuration-changed"
    for (const value of [lostAcknowledgement, unsentDraft, unknownDelivery])
      expect(conversationNotice(value)).toEqual({
        title: "Conversation setup changed",
        description: "This chat uses an older setup. Start a new chat.",
        retry: null,
      })
    expect(unknownDelivery.turns[0]).toMatchObject({ receipt: "unknown" })
    expect(unsentDraft.turns[0]).toMatchObject({ receipt: "failed" })
  })
  it("does not show a notification for a healthy conversation", () => {
    expect(conversationNotice(conversation("tab"))).toBeNull()
  })
})
