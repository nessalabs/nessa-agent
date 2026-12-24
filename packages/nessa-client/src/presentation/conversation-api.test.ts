import { productMethodResults } from "../generated/product-shapes.js"
import { fittingAnswer, productShape } from "../protocol/product-shape.js"
import { questionTargets } from "../domain/question-target.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { NessaRequestTooLargeError } from "../ports/request-too-large-error.js"
import { refusalCode } from "../application/refusal-code.js"
import { expect, it, vi } from "vitest"
import { executionTargets } from "../domain/execution-target.js"
import { permissionTargets } from "../domain/permission-target.js"
import { conversationTitle, createConversationApi } from "./conversation-api.js"
import { longestWait } from "../domain/method-waits.js"
import {
  NessaConversationMutationError,
  NessaConversationControlError,
} from "../application/conversation-mutation-error.js"
import {
  bounds,
  ConversationErrorCode,
  type ConversationToolPolicy,
  type ConversationPermission,
  type ConversationView,
} from "../generated/product.js"

const asLongAsAStart = { atLeastMs: 368_000 }
const conversationId = "00000000-0000-4000-8000-000000000001"

const view: ConversationView = {
  conversationId,
  artifacts: [],
  artifactsTotal: 0,
  notes: [],
  unreadable: [],
  unreadableTruncated: false,
  handoffs: [],
  approvalMode: "ask",
  model: "claude-sonnet-5",
  approvalModes: [
    {
      id: "ask",
      name: "Provider asks",
      description: "The provider requests approval where required.",
    },
  ],
  title: "Flights to Lisbon",
  revision: "opaque-1",
  serverNowMs: 1_700_000_000_000,
  messages: [],
  pending: [],
  permissions: [],
  questions: [],
  tools: [],
  capabilities: {
    queue: true,
    steer: true,
    resume: true,
    permissions: true,
    imageInput: false,
    agentFeatures: {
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
    },
  },
  lifecycle: { phase: "attached" },
  truncated: false,
  earlier: false,
  queueComplete: true,
  transcriptState: "complete",
}
function reviewTarget(permissionId = "permission") {
  return permissionTargets({
    conversationId,
    permissions: [
      {
        review: "0123456789abcdef0123456789abcdef",
        executionId: "execution",
        permissionId,
        options: [{ id: "allow" }, { id: "option" }],
      },
    ],
  })[0]!
}

it("passes the initial model and mode only on creation", async () => {
  const request = vi.fn().mockResolvedValue({ conversationId })
  const api = createConversationApi({ request }, () => "generated")
  await api.create({
    conversationId,
    requestId: "create-model",
    agent: "claude",
    model: "claude-sonnet-5",
    approvalMode: "auto",
  })
  expect(request).toHaveBeenCalledWith(
    "conversation.create",
    {
      conversationId,
      requestId: "create-model",
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "auto",
    },
    asLongAsAStart,
  )
})

it("passes the SSH host a conversation runs on only when one is named", async () => {
  const request = vi.fn().mockResolvedValue({ conversationId })
  const api = createConversationApi({ request }, () => "generated")
  await api.create({ conversationId, requestId: "create-here" })
  await api.create({ conversationId, requestId: "create-there", environment: "devbox" })
  expect(request.mock.calls.map(([, params]) => params)).toEqual([
    { conversationId, requestId: "create-here" },
    { conversationId, requestId: "create-there", environment: "devbox" },
  ])
})

it("passes the channel a conversation is in only when one is named", async () => {
  const request = vi.fn().mockResolvedValue({ conversationId })
  const api = createConversationApi({ request }, () => "generated")
  await api.create({ conversationId, requestId: "create-default" })
  await api.create({ conversationId, requestId: "create-in", channelId: "ch_aaaaaaaaaa" })
  expect(request.mock.calls.map(([, params]) => params)).toEqual([
    { conversationId, requestId: "create-default" },
    { conversationId, requestId: "create-in", channelId: "ch_aaaaaaaaaa" },
  ])
})

it("correlates an acknowledged mode change and rejects a mismatched reply", async () => {
  const request = vi.fn().mockResolvedValue({ requestId: "mode-1", mode: "auto" })
  const api = createConversationApi({ request }, () => "generated")
  await expect(
    api.setApprovalMode(conversationId, "auto", { requestId: "mode-1" }),
  ).resolves.toEqual({
    requestId: "mode-1",
    mode: "auto",
  })
  expect(request).toHaveBeenCalledWith(
    "conversation.setApprovalMode",
    {
      conversationId,
      requestId: "mode-1",
      mode: "auto",
    },
    asLongAsAStart,
  )
  request.mockResolvedValue({ requestId: "mode-1", mode: "ask" })
  await expect(
    api.setApprovalMode(conversationId, "auto", { requestId: "mode-1" }),
  ).rejects.toBeInstanceOf(NessaConversationControlError)
})

it("sets the gateway usage-limit preference without naming a conversation", async () => {
  const request = vi.fn().mockResolvedValue({ requestId: "pref-1", enabled: true })
  const api = createConversationApi({ request }, () => "id")
  await expect(
    api.setUsageLimitAutoContinue(true, { requestId: "pref-1" }),
  ).resolves.toEqual({
    requestId: "pref-1",
    enabled: true,
  })
  expect(request).toHaveBeenCalledWith("conversation.setUsageLimitAutoContinue", {
    requestId: "pref-1",
    enabled: true,
  })
  request.mockResolvedValue({ requestId: "pref-1", enabled: false })
  await expect(
    api.setUsageLimitAutoContinue(true, { requestId: "pref-1" }),
  ).rejects.toThrow(/for another enabled/)
})
it("validates attachment lifecycle fields and their cross-field agreement", async () => {
  const api = createConversationApi(
    { request: vi.fn().mockResolvedValue(view) },
    () => "id",
  )
  await expect(api.read(conversationId)).resolves.toMatchObject({
    lifecycle: { phase: "attached" },
  })
  for (const lifecycle of [
    { phase: "failed" },
    { phase: "starting", failure: { code: "provider", message: "failed" } },
    { phase: "failed", failure: { code: "unknown", message: "failed" } },
    { phase: "failed", failure: { code: "provider", message: "" } },
    {
      phase: "attached",
      evidenceFailure: { code: "provider", message: "failed" },
    },
  ]) {
    const invalid = createConversationApi(
      { request: vi.fn().mockResolvedValue({ ...view, lifecycle }) },
      () => "id",
    )
    await expect(invalid.read(conversationId)).rejects.toThrow()
  }
  const exactUtf8 = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        ...view,
        lifecycle: {
          phase: "failed",
          failure: { code: "provider", message: "😀".repeat(512) },
        },
      }),
    },
    () => "id",
  )
  await expect(exactUtf8.read(conversationId)).resolves.toBeDefined()
  const exactEvidenceUtf8 = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        ...view,
        lifecycle: {
          phase: "attached",
          evidenceFailure: { code: "audit", message: "😀".repeat(512) },
        },
      }),
    },
    () => "id",
  )
  await expect(exactEvidenceUtf8.read(conversationId)).resolves.toBeDefined()
  const oversizedUtf8 = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        ...view,
        lifecycle: {
          phase: "failed",
          failure: { code: "provider", message: "😀".repeat(513) },
        },
      }),
    },
    () => "id",
  )
  await expect(oversizedUtf8.read(conversationId)).rejects.toThrow(
    "Invalid conversation.read answer",
  )
  const oversizedEvidenceUtf8 = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        ...view,
        lifecycle: {
          phase: "absent",
          evidenceFailure: { code: "audit", message: "😀".repeat(513) },
        },
      }),
    },
    () => "id",
  )
  await expect(oversizedEvidenceUtf8.read(conversationId)).rejects.toThrow(
    "Invalid conversation.read answer",
  )
})

it("waits for a create as long as a start takes, and the ordinary time for a read and a send", async () => {
  const request = vi.fn(async (method: string, params: unknown) => {
    if (method === "conversation.create") return { conversationId }
    if (method === "conversation.read") return view
    return {
      executionId: (params as { executionId: string }).executionId,
      disposition: "queued",
    }
  })
  const api = createConversationApi({ request }, () => "identity")
  await api.create({ conversationId })
  await api.read(conversationId)
  await api.submit(api.prepare(conversationId, "hello"))
  expect(request.mock.calls.map((call: unknown[]) => call[2])).toEqual([
    asLongAsAStart,
    undefined,
    undefined,
  ])
})
it("owns immutable message and action identities through an uncertain retry", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("connection lost"))
    .mockResolvedValueOnce({ executionId: "execution", disposition: "queued" })
  const api = createConversationApi({ request }, () => "unused")
  const options = { executionId: "execution", requestId: "action" }
  const error = await api
    .submit(api.prepare(conversationId, "hello", [], [], options))
    .catch((error) => error)
  options.executionId = "edited-id"
  options.requestId = "edited-action"
  expect(error).toBeInstanceOf(NessaConversationMutationError)
  expect(error).toMatchObject({
    conversationId: conversationId,
    executionId: "execution",
    requestId: "action",
  })
  expect(request).toHaveBeenCalledTimes(1)
  expect(await error.retry()).toMatchObject({
    conversationId,
    executionId: "execution",
    disposition: "queued",
    requestId: "action",
  })
  expect(request.mock.calls[0]).toEqual(request.mock.calls[1])
  expect(request.mock.calls[1][1]).toEqual({
    conversationId: conversationId,
    executionId: "execution",
    requestId: "action",
    text: "hello",
    attachments: [],
    files: [],
  })
})
it("generates distinct identities per intentional message, retaining each on retry", async () => {
  let next = 0
  const request = vi.fn(async (_method: string, params: unknown) => ({
    executionId: (params as { executionId: string }).executionId,
    disposition: "queued",
  }))
  const api = createConversationApi({ request }, () => `id-${++next}`)
  expect(await api.submit(api.prepare(conversationId, "same text", []))).toMatchObject({
    executionId: "id-1",
    requestId: "id-2",
  })
  expect(await api.submit(api.prepare(conversationId, "same text", []))).toMatchObject({
    executionId: "id-3",
    requestId: "id-4",
  })
})
it("retains generated conversation identity when creation acknowledgement is lost", async () => {
  const ids = [conversationId, "create-request"]
  let next = 0
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("offline"))
    .mockResolvedValueOnce({ conversationId })
  const api = createConversationApi({ request }, () => ids[next++]!)
  const error = await api.create().catch((error) => error)
  expect(error.conversationId).toBe(conversationId)
  expect(await error.retry()).toEqual({ conversationId })
  expect(request.mock.calls[0]).toEqual(request.mock.calls[1])
  expect(next).toBe(2)
})
it("rejects terminal executions that remain pending or actionable", async () => {
  const terminal = {
    executionId: "finished",
    turn: 0,
    userText: "done",
    attachments: [],
    files: [],
    parts: [],
    status: "completed",
  } as const
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "id")
  for (const invalid of [
    {
      ...view,
      messages: [terminal],
      pending: [
        {
          executionId: "finished",
          text: "done",
          attachments: [],
          files: [],
          mode: "queued",
        },
      ],
    },
  ]) {
    request.mockResolvedValueOnce(invalid)
    await expect(api.read(conversationId)).rejects.toThrow()
  }
})
it("routes every control with stable action and target identities", async () => {
  const request = vi.fn(async (_method: string, params: unknown) => ({
    requestId: (params as { requestId: string }).requestId,
    applied: true,
  }))
  const api = createConversationApi({ request }, () => "action")
  await api.remove(
    executionTargets({ ...view, pending: [{ executionId: "execution" }] })[0]!,
  )
  await api.answer(reviewTarget("review"), "allow")
  await api.cancel(reviewTarget("review"), "user withdrew")
  await api.close(conversationId)
  await api.archive(conversationId)
  await api.unarchive(conversationId)
  await api.delete(conversationId)
  expect(request.mock.calls.map((call) => call[0])).toEqual([
    "conversation.remove",
    "conversation.answer",
    "conversation.cancel",
    "conversation.close",
    "conversation.archive",
    "conversation.unarchive",
    "conversation.delete",
  ])
  expect(request.mock.calls.at(-1)![1]).toEqual({ conversationId, requestId: "action" })
  await api.delete(conversationId, { deleteArtifacts: true })
  expect(request.mock.calls.at(-1)![1]).toEqual({
    conversationId,
    requestId: "action",
    deleteArtifacts: true,
  })
  expect(request.mock.calls[1][1]).toEqual({
    conversationId: conversationId,
    requestId: "action",
    executionId: "execution",
    review: "0123456789abcdef0123456789abcdef",
    permissionId: "review",
    optionId: "allow",
  })
})
it("makes a typed title one the gateway keeps", () => {
  expect(conversationTitle("  Rain \n  plan\t ")).toBe("Rain plan")
  expect(conversationTitle(" \n\t ")).toBeNull()
  // Control characters, and U+0085, which JavaScript's \s leaves and the gateway folds.
  expect(conversationTitle("Plan\u0007trip\u0085now")).toBe("Plan trip now")
  expect(conversationTitle("\u0000\u001f")).toBeNull()
  // Cut by code point, at the published maximum, and never ending in a space.
  const long = conversationTitle(`${"🌧".repeat(48)} more`)
  expect(Array.from(long ?? "")).toHaveLength(48)
  expect(conversationTitle(`${"a".repeat(47)} b`)).toBe("a".repeat(47))
})

it("renames a conversation with the title as given and its own request identity", async () => {
  const request = vi.fn(async (_method: string, params: unknown) => ({
    requestId: (params as { requestId: string }).requestId,
    applied: true,
  }))
  const api = createConversationApi({ request }, () => "rename")
  await expect(api.rename(conversationId, "Lisbon in May")).resolves.toEqual({
    requestId: "rename",
    applied: true,
  })
  expect(request).toHaveBeenCalledWith("conversation.rename", {
    conversationId,
    requestId: "rename",
    title: "Lisbon in May",
  })
  // The gateway decides what a title may be: the client sends it unaltered.
  await api.rename(conversationId, " two  spaces ", { requestId: "again" })
  expect(request.mock.calls.at(-1)![1]).toEqual({
    conversationId,
    requestId: "again",
    title: " two  spaces ",
  })
  // Refused before anything is sent, as every control's target is.
  expect(() => api.rename("not-a-uuid", "Lisbon")).toThrow(TypeError)
  // An answer for another request is not this rename's.
  request.mockResolvedValueOnce({ requestId: "other", applied: true })
  await expect(api.rename(conversationId, "Lisbon")).rejects.toThrow()
})
it("switches a conversation's agent under its own request identity", async () => {
  const request = vi.fn(async (_method: string, params: unknown) => ({
    requestId: (params as { requestId: string }).requestId,
    applied: true,
    approvalMode: "auto",
  }))
  const api = createConversationApi({ request }, () => "switch")
  await expect(
    api.switchAgent(conversationId, "codex", "gpt-5.5-codex"),
  ).resolves.toEqual({ requestId: "switch", applied: true, approvalMode: "auto" })
  expect(request).toHaveBeenCalledWith(
    "conversation.switchAgent",
    {
      conversationId,
      requestId: "switch",
      agent: "codex",
      model: "gpt-5.5-codex",
    },
    asLongAsAStart,
  )
  expect(() => api.switchAgent("not-a-uuid", "codex", "m")).toThrow(TypeError)
  request.mockResolvedValueOnce({
    requestId: "other",
    applied: true,
    approvalMode: "auto",
  })
  await expect(api.switchAgent(conversationId, "codex", "m")).rejects.toThrow()
})
it("[MODEL-070|test|client-decodes-switch-result-and-mutation-users] checks the mode only for switch receipts", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "switch")
  for (const response of [
    { requestId: "switch", applied: true, approvalMode: "ask" },
    { requestId: "switch", applied: false },
  ]) {
    request.mockResolvedValueOnce(response)
    await expect(api.switchAgent(conversationId, "codex", "m")).resolves.toEqual(response)
  }
  for (const response of [
    { requestId: "switch", applied: true },
    { requestId: "switch", applied: false, approvalMode: "ask" },
    { requestId: "switch", applied: true, approvalMode: "invented" },
  ]) {
    request.mockResolvedValueOnce(response)
    await expect(api.switchAgent(conversationId, "codex", "m")).rejects.toBeInstanceOf(
      NessaConversationControlError,
    )
  }
  const mutations = Object.entries(productMethodResults).filter(([, results]) =>
    results?.includes("ConversationMutationResult"),
  )
  expect(mutations).toHaveLength(14)
  for (const [method] of mutations)
    for (const applied of [true, false]) {
      const response = { requestId: "action", applied }
      expect(fittingAnswer(method, response)).toEqual(response)
    }
})

it.each(["queued", "steering"] as const)(
  "copies and checks expected selection before a %s submission",
  async (mode) => {
    const request = vi
      .fn()
      .mockRejectedValue(
        new NessaRpcError("selection_changed", "changed", undefined, undefined, "no"),
      )
    const api = createConversationApi({ request }, () => "command")
    const expectedSelection = { agent: "claude", model: "original" }
    const prepared = api.prepare(conversationId, "hello", [], [], {
      expectedSelection,
      mode,
    })
    expectedSelection.model = "edited"
    expect(Object.isFrozen(prepared.expectedSelection)).toBe(true)
    await expect(api.submit(prepared)).rejects.toMatchObject({
      uncertain: false,
      code: "selection_changed",
    })
    expect(request).toHaveBeenCalledWith(
      mode === "queued" ? "conversation.send" : "conversation.steer",
      expect.objectContaining({
        expectedSelection: { agent: "claude", model: "original" },
      }),
    )
    expect(() =>
      api.prepare(conversationId, "hello", [], [], {
        expectedSelection: { agent: "", model: "m" },
      }),
    ).toThrow(TypeError)
    expect(request).toHaveBeenCalledTimes(1)
  },
)

it("carries the intended agent and reports a stale selection as terminal", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError("selection_changed", "changed", undefined, undefined, "no"),
    )
  const api = createConversationApi({ request }, () => "command")
  await expect(
    api.setModel(conversationId, "m", { agent: "claude" }),
  ).rejects.toMatchObject({ uncertain: false, code: "selection_changed" })
  expect(request).toHaveBeenCalledWith(
    "conversation.setModel",
    {
      conversationId,
      requestId: "command",
      model: "m",
      agent: "claude",
    },
    asLongAsAStart,
  )
})

it("starts a conversation fresh under its own request identity", async () => {
  const request = vi.fn(async (_method: string, params: unknown) => ({
    requestId: (params as { requestId: string }).requestId,
    applied: true,
  }))
  const api = createConversationApi({ request }, () => "fresh")
  await expect(api.startFresh(conversationId)).resolves.toEqual({
    requestId: "fresh",
    applied: true,
  })
  expect(request).toHaveBeenCalledWith(
    "conversation.startFresh",
    {
      conversationId,
      requestId: "fresh",
    },
    asLongAsAStart,
  )
  expect(() => api.startFresh("not-a-uuid")).toThrow(TypeError)
  request.mockResolvedValueOnce({ requestId: "other", applied: true })
  await expect(api.startFresh(conversationId)).rejects.toThrow()
})
it("forks a conversation into the identity it was given", async () => {
  const forked = "6f1c1c4e-2b0a-4f0e-9a51-0d7f7b0f3a11"
  const request = vi.fn(async (_method: string, params: unknown) => ({
    conversationId: (params as { conversationId: string }).conversationId,
  }))
  const api = createConversationApi({ request }, () => forked)
  await expect(api.fork(conversationId)).resolves.toEqual({ conversationId: forked })
  expect(request).toHaveBeenCalledWith(
    "conversation.fork",
    {
      conversationId: forked,
      requestId: forked,
      sourceConversationId: conversationId,
    },
    asLongAsAStart,
  )
  await api.fork(conversationId, { title: "Side chat: Lisbon", side: true })
  expect(request).toHaveBeenLastCalledWith(
    "conversation.fork",
    {
      conversationId: forked,
      requestId: forked,
      sourceConversationId: conversationId,
      title: "Side chat: Lisbon",
      side: true,
    },
    asLongAsAStart,
  )
  expect(() => api.fork("not-a-uuid")).toThrow(TypeError)
  // An answer naming another conversation is not this fork's.
  request.mockResolvedValueOnce({ conversationId })
  await expect(api.fork(conversationId)).rejects.toThrow()
})
it("stops the named turn without closing the attachment", async () => {
  const request = vi.fn(async () => ({
    requestId: "action",
    stage: "settled",
    outcome: "cancelled",
  }))
  const api = createConversationApi({ request }, () => "action")
  await expect(
    api.stop(executionTargets({ ...view, pending: [{ executionId: "turn" }] })[0]!),
  ).resolves.toEqual({
    requestId: "action",
    stage: "settled",
    outcome: "cancelled",
  })
  expect(request).toHaveBeenCalledWith(
    "conversation.stop",
    {
      conversationId,
      requestId: "action",
      executionId: "turn",
    },
    asLongAsAStart,
  )
})
it("accepts bounded full replacement views and rejects mismatched identities or invalid choices", async () => {
  const request = vi.fn().mockResolvedValue(view)
  const api = createConversationApi({ request }, () => "id")
  expect(await api.read(conversationId)).toEqual(view)
  for (const invalid of [
    { ...view, conversationId: "another" },
    { ...view, capabilities: { ...view.capabilities, steer: "true" } },
    {
      ...view,
      messages: [
        {
          executionId: "e",
          turn: 0,
          userText: "hi",
          attachments: [],
          files: [],
          parts: [
            { offset: 0, kind: "thought", text: "", toolId: "", noticeId: "" },
            { offset: 1, kind: "text", text: "", toolId: "", noticeId: "" },
          ],
          status: "maybe",
        },
      ],
    },
  ]) {
    request.mockResolvedValueOnce(invalid)
    await expect(api.read(conversationId)).rejects.toThrow()
  }
})
it("rejects duplicate identities and impossible steering order at the response boundary", async () => {
  const message = {
    executionId: "first",
    turn: 0,
    userText: "hello",
    attachments: [],
    files: [],
    parts: [],
    status: "completed",
  } as const
  const permission = {
    review: "0123456789abcdef0123456789abcdef",
    origin: "harness",
    toolName: "shell",
  }
  const tool = {
    executionId: "first",
    toolId: "tool",
    title: "Run",
    kind: "execute",
    status: "completed",
    input: "{}",
    details: "done",
    nativeHooks: "off",
  }
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "id")
  for (const invalid of [
    { ...view, messages: [message, message] },
    {
      ...view,
      pending: [
        {
          executionId: "waiting",
          text: "one",
          attachments: [],
          files: [],
          mode: "queued",
        },
        {
          executionId: "waiting",
          text: "two",
          attachments: [],
          files: [],
          mode: "steering",
        },
      ],
    },
    { ...view, permissions: [permission, permission] },
    { ...view, tools: [tool, tool] },
    {
      ...view,
      messages: [
        {
          executionId: "steer",
          turn: 0,
          userText: "correction",
          attachments: [],
          files: [],
          parts: [],
          status: "injected",
          steeringTarget: "later",
          steeringOffset: 0,
        },
        { ...message, executionId: "later" },
      ],
    },
    {
      ...view,
      messages: [
        {
          executionId: "self",
          turn: 0,
          userText: "correction",
          attachments: [],
          files: [],
          parts: [],
          status: "injected",
          steeringTarget: "self",
          steeringOffset: 0,
        },
      ],
    },
    {
      ...view,
      messages: [
        {
          executionId: "steer",
          turn: 0,
          userText: "correction",
          attachments: [],
          files: [],
          parts: [],
          status: "injected",
        },
      ],
    },
    {
      ...view,
      messages: [
        {
          ...message,
          steeringTarget: "earlier",
          steeringOffset: 0,
        },
      ],
      truncated: true,
    },
  ]) {
    request.mockResolvedValueOnce(invalid)
    await expect(api.read(conversationId)).rejects.toThrow()
  }
})

it("accepts bounded omissions and the intentional pending-message overlap", async () => {
  const request = vi.fn().mockResolvedValue({
    ...view,
    truncated: true,
    queueComplete: false,
    transcriptState: "complete",
    messages: [
      {
        executionId: "steer",
        turn: 0,
        userText: "correction",
        attachments: [],
        files: [],
        parts: [],
        status: "injected",
        steeringTarget: "omitted-target",
        steeringOffset: 2,
      },
      {
        executionId: "waiting",
        turn: 0,
        userText: "next",
        attachments: [],
        files: [],
        parts: [],
        status: "queued",
      },
    ],
    pending: [
      {
        executionId: "waiting",
        text: "next",
        attachments: [],
        files: [],
        mode: "queued",
      },
    ],
    permissions: [
      {
        review: "0123456789abcdef0123456789abcdef",
        origin: "harness",
        toolName: "shell",
      },
    ],
    tools: [
      {
        executionId: "omitted-execution",
        toolId: "omitted-tool",
        title: "Run",
        kind: "execute",
        status: "running",
        input: "{}",
        details: "",
        nativeHooks: "off",
      },
    ],
  })
  const api = createConversationApi({ request }, () => "id")
  await expect(api.read(conversationId)).resolves.toMatchObject({
    truncated: true,
    queueComplete: false,
    transcriptState: "complete",
  })
})
it("rejects a response acknowledging a different execution or action", async () => {
  const request = vi
    .fn()
    .mockResolvedValue({ executionId: "other", disposition: "queued" })
  const api = createConversationApi({ request }, () => "id")
  await expect(
    api.submit(
      api.prepare(conversationId, "correction", [], [], {
        ...{ executionId: "expected" },
        mode: "steering",
      }),
    ),
  ).rejects.toBeInstanceOf(NessaConversationMutationError)
  request.mockResolvedValue({ requestId: "other", applied: true })
  await expect(
    api.close(conversationId, { requestId: "expected" }),
  ).rejects.toBeInstanceOf(NessaConversationControlError)
})

it("never offers a replay for controls whose acknowledgement was lost", async () => {
  const request = vi.fn().mockRejectedValue(new Error("connection lost after effect"))
  const api = createConversationApi({ request }, () => "action")
  const controls = [
    () => api.close(conversationId),
    () =>
      api.remove(
        executionTargets({ ...view, pending: [{ executionId: "execution" }] })[0]!,
      ),
    () => api.answer(reviewTarget(), "allow"),
    () => api.cancel(reviewTarget(), "withdrawn"),
  ]
  for (const control of controls) {
    const error = await control().catch((error: unknown) => error)
    expect(error).toBeInstanceOf(NessaConversationControlError)
    expect(error).toMatchObject({ uncertain: true, requestId: "action" })
    expect(error).not.toHaveProperty("retry")
  }
  expect(request).toHaveBeenCalledTimes(4)
})

it("correlates a question answer acknowledgement with its action", async () => {
  const request = vi
    .fn()
    .mockResolvedValue({ requestId: "question-action", applied: true })
  const api = createConversationApi({ request }, () => "question-action")
  await expect(
    api.answerQuestion(
      questionTargets({
        conversationId,
        questions: [
          {
            question: "0123456789abcdef0123456789abcdef",
            executionId: "execution",
            questionId: "ask",
            message: "Ask",
            questions: [],
          },
        ],
      })[0]!,
      null,
    ),
  ).resolves.toEqual({ requestId: "question-action", applied: true })
  expect(request).toHaveBeenCalledWith("conversation.answerQuestion", {
    conversationId,
    executionId: "execution",
    question: "0123456789abcdef0123456789abcdef",
    questionId: "ask",
    requestId: "question-action",
    choices: null,
  })
})

it.each([false, true])(
  "reconciles a lost question answer without replay when consumed is %s",
  async (consumed) => {
    const ask = {
      question: "0123456789abcdef0123456789abcdef",
      executionId: "execution",
      questionId: "ask",
      message: "Choose an environment",
      questions: [
        {
          key: "environment",
          prompt: "Where?",
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "staging", label: "Staging" }],
        },
      ],
    }
    let waiting = true
    let answers = 0
    const request = vi.fn(async (method: string, params: Record<string, unknown>) => {
      if (method === "conversation.read")
        return {
          ...view,
          messages: [
            {
              executionId: "execution",
              turn: 0,
              userText: "Deploy",
              attachments: [],
              files: [],
              parts: [],
              status: "running",
            },
          ],
          // A view lists it by its entry; what it asks is read apart.
          questions: waiting ? [{ question: ask.question, message: ask.message }] : [],
        }
      expect(method).toBe("conversation.answerQuestion")
      expect(waiting).toBe(true)
      answers += 1
      if (answers === 1) {
        if (consumed) waiting = false
        // The client cannot distinguish loss before consumption from loss of
        // an acknowledgement after consumption. The current read can.
        throw new Error("acknowledgement lost")
      }
      waiting = false
      return { requestId: params.requestId, applied: true }
    })
    const api = createConversationApi({ request }, () => "generated")
    const choices = [{ key: "environment", values: ["staging"] }]
    const error = await api
      .answerQuestion(
        questionTargets({ conversationId, questions: [ask] })[0]!,
        choices,
        {
          requestId: "lost-answer",
        },
      )
      .catch((error: unknown) => error)
    expect(error).toBeInstanceOf(NessaConversationControlError)
    expect(error).toMatchObject({
      uncertain: true,
      conversationId,
      executionId: "execution",
      requestId: "lost-answer",
      permissionSelection: undefined,
    })
    expect(error).not.toHaveProperty("retry")
    const current = await api.read(conversationId)
    expect(current.questions).toEqual(
      consumed ? [] : [{ question: ask.question, message: ask.message }],
    )
    expect(answers).toBe(1)
    if (current.questions.length) {
      // A fresh read may justify a new deliberate action, not replay of the
      // failed action. The provider remains the owner of ask consumption.
      await expect(
        api.answerQuestion(
          questionTargets({ conversationId, questions: [ask] })[0]!,
          choices,
          {
            requestId: "deliberate-answer",
          },
        ),
      ).resolves.toEqual({ requestId: "deliberate-answer", applied: true })
      expect(answers).toBe(2)
      expect(request.mock.calls.at(-1)?.[1].requestId).toBe("deliberate-answer")
    }
  },
)

it("keeps question refusal and mismatched acknowledgement in the shared control contract", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(
      new NessaRpcError("invalid_request", "invalid_request", undefined, undefined, "no"),
    )
    .mockResolvedValueOnce({ requestId: "another-action", applied: true })
  const api = createConversationApi({ request }, () => "question-action")
  const refused = await api
    .answerQuestion(
      questionTargets({
        conversationId,
        questions: [
          {
            question: "0123456789abcdef0123456789abcdef",
            executionId: "execution",
            questionId: "ask",
            message: "Ask",
            questions: [],
          },
        ],
      })[0]!,
      null,
    )
    .catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(NessaConversationControlError)
  expect(refused).toMatchObject({ uncertain: false, requestId: "question-action" })
  expect(refused).not.toHaveProperty("retry")
  const mismatched = await api
    .answerQuestion(
      questionTargets({
        conversationId,
        questions: [
          {
            question: "0123456789abcdef0123456789abcdef",
            executionId: "execution",
            questionId: "ask",
            message: "Ask",
            questions: [],
          },
        ],
      })[0]!,
      null,
    )
    .catch((error: unknown) => error)
  expect(mismatched).toBeInstanceOf(NessaConversationControlError)
  expect(mismatched).toMatchObject({ uncertain: true, requestId: "question-action" })
  expect(mismatched).not.toHaveProperty("retry")
})

it("preserves every typed permission selection state independently of its diagnostic", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "action")
  for (const permissionSelection of ["pending", "consumed", "unknown"] as const) {
    request.mockRejectedValueOnce(
      new NessaRpcError(
        "audit_unavailable",
        "audit_unavailable",
        { selectionState: permissionSelection },
        undefined,
        permissionSelection === "pending" ? "no" : "unknown",
      ),
    )
    const error = await api
      .answer(reviewTarget(), "allow")
      .catch((error: unknown) => error)
    expect(error).toBeInstanceOf(NessaConversationControlError)
    expect(error).toMatchObject({
      permissionSelection,
      uncertain: permissionSelection !== "pending",
    })
  }
})

it("does not infer permission selection from an error code or malformed details", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new NessaRpcError("audit_unavailable", "consumed"))
    .mockRejectedValueOnce(
      new NessaRpcError("audit_unavailable", "audit_unavailable", {
        selectionState: "consumed-ish",
      }),
    )
    .mockRejectedValueOnce(
      new NessaRpcError("audit_unavailable", "audit_unavailable", {
        selectionState: "consumed",
        contradictory: true,
      }),
    )
  const api = createConversationApi({ request }, () => "action")
  for (let attempt = 0; attempt < 3; attempt += 1) {
    const error = await api
      .answer(reviewTarget(), "allow")
      .catch((error: unknown) => error)
    expect(error).toMatchObject({ permissionSelection: undefined })
  }
})

it("never treats permission details as state for a different control", async () => {
  const request = vi.fn().mockRejectedValue(
    new NessaRpcError("audit_unavailable", "audit_unavailable", {
      selectionState: "consumed",
    }),
  )
  const api = createConversationApi({ request }, () => "action")
  const error = await api
    .remove(executionTargets({ ...view, pending: [{ executionId: "execution" }] })[0]!)
    .catch((error: unknown) => error)
  expect(error).toMatchObject({ permissionSelection: undefined, uncertain: true })
})

it.each([
  // Three different situations, and only one of them is fixed by configuring
  // anything. A caller told the wrong one goes and changes what was never the
  // problem — so each states its own, and none of them is uncertain: the
  // gateway refused before the command reached an agent.
  ["conversations_not_configured", "not set up to run conversations"],
  ["agent_not_configured", "not set up for the agent"],
  ["agent_unsupported", "this version of Nessa cannot open"],
])(
  "reports %s as its own known rejection rather than unknown delivery",
  async (code, said) => {
    const request = vi
      .fn()
      .mockRejectedValue(new NessaRpcError(code, code, undefined, undefined, "no"))
    const ids = [conversationId, "identity"]
    let next = 0
    const api = createConversationApi({ request }, () => ids[next++]!)
    const error = await api.create().catch((error) => error)
    expect(error).toBeInstanceOf(NessaConversationMutationError)
    expect(error.uncertain).toBe(false)
    expect(error.message).toContain(said)
  },
)

it.each(["toString", "constructor", "valueOf", "__proto__", "hasOwnProperty"])(
  "treats a gateway answering %s as a failure it cannot explain",
  async (code) => {
    // The code is wire text, and the refusal table is an object, so asking it
    // whether it holds a key answered for every name on `Object.prototype`.
    // A frame saying `toString` was read as a refusal this gateway had stated
    // — certain, so the panel would say the command was never admitted — with
    // a native function printed where the explanation belongs.
    const request = vi.fn().mockRejectedValue(new NessaRpcError(code, code))
    const ids = [conversationId, "identity"]
    let next = 0
    const api = createConversationApi({ request }, () => ids[next++]!)
    const error = await api.create().catch((error) => error)
    expect(error).toBeInstanceOf(NessaConversationMutationError)
    expect(error.uncertain).toBe(true)
    expect(error.message).toBe("Conversation command failed")
  },
)

it.each([
  // Every control resolves the conversation before it is dispatched, so each
  // meets exactly the refusals a creation meets. Saying "we do not know what
  // happened" for those is true of the delivery and useless to the person: the
  // reason is the whole fix, and the gateway had already given it.
  ["conversations_not_configured", "not set up to run conversations"],
  ["agent_not_configured", "not set up for the agent"],
  ["agent_unsupported", "this version of Nessa cannot open"],
])(
  "explains %s to a control, the way it explains it to a creation",
  async (code, said) => {
    const request = vi
      .fn()
      .mockRejectedValue(new NessaRpcError(code, code, undefined, undefined, "no"))
    const api = createConversationApi({ request }, () => "identity")
    for (const failed of [
      await api.close(conversationId).catch((error) => error),
      await api.cancel(reviewTarget(), "no longer needed").catch((error) => error),
      await api
        .remove(
          executionTargets({ ...view, pending: [{ executionId: "execution" }] })[0]!,
        )
        .catch((error) => error),
      await api.answer(reviewTarget(), "option").catch((error) => error),
    ]) {
      expect(failed).toBeInstanceOf(NessaConversationControlError)
      expect(failed.message).toContain(said)
      expect(failed.uncertain).toBe(false)
    }
  },
)

it("names the remedy for a gateway missing the agent, not just the symptom", () => {
  // A person told only that the agent is not set up has nowhere to go. This is
  // the one refusal with an answer short enough to state, so it states it.
  const error = new NessaConversationMutationError(
    conversationId,
    "identity",
    undefined,
    new NessaRpcError("agent_not_configured", "agent_not_configured"),
    async () => undefined,
  )
  expect(error.message).toContain("agents.runtimes")
  expect(error.message).toContain("just server")
})
it("reports invalid requests as known pre-admission rejections", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError("invalid_request", "invalid_request", undefined, undefined, "no"),
    )
  const api = createConversationApi({ request }, () => "identity")
  const sendError = await api
    .submit(api.prepare(conversationId, "hello", []))
    .catch((error) => error)
  const closeError = await api.close(conversationId).catch((error) => error)
  expect(sendError).toMatchObject({ uncertain: false })
  expect(closeError).toMatchObject({ uncertain: false })
})

it("says the agent was still starting and that the same command may be retried", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError(
        "agent_startup_deadline",
        "agent_startup_deadline",
        undefined,
        undefined,
        "no",
      ),
    )
  const api = createConversationApi({ request }, () => "identity")
  const error = await api
    .submit(api.prepare(conversationId, "hello"))
    .catch((error) => error)
  expect(error).toBeInstanceOf(NessaConversationMutationError)
  expect(error.code).toBe(ConversationErrorCode.AgentStartupDeadline)
  // Startup runs before any input reaches the provider: this is a rejection,
  // not an unknown delivery.
  expect(error.uncertain).toBe(false)
  expect(error.message).toContain("still starting")
  expect(error.message).toContain("Retry normally succeeds")
})

it("treats a startup deadline on a control as a rejection before it was applied", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError(
        "agent_startup_deadline",
        "agent_startup_deadline",
        undefined,
        undefined,
        "no",
      ),
    )
  const api = createConversationApi({ request }, () => "identity")
  const error = await api.close(conversationId).catch((error) => error)
  expect(error).toBeInstanceOf(NessaConversationControlError)
  expect(error.code).toBe(ConversationErrorCode.AgentStartupDeadline)
  // Startup ends before the control could reach the provider, so nothing was
  // applied and the caller is not left guessing.
  expect(error.uncertain).toBe(false)
})

it("leaves an unrecognized gateway code untyped instead of guessing a meaning", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(new NessaRpcError("invented_code", "invented_code"))
  const api = createConversationApi({ request }, () => "identity")
  const sendError = await api
    .submit(api.prepare(conversationId, "hello"))
    .catch((error) => error)
  expect(sendError.code).toBeUndefined()
  expect(sendError.uncertain).toBe(true)
  expect(sendError.message).toBe("Conversation command failed")
  // Codes the socket answers with before dispatch are gateway rejections, but
  // they are not conversation codes, so they stay untyped here too.
  const forbidden = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError("forbidden", "forbidden", undefined, undefined, "no"),
    )
  const closeError = await createConversationApi({ request: forbidden }, () => "identity")
    .close(conversationId)
    .catch((error) => error)
  expect(closeError.code).toBeUndefined()
  expect(closeError.uncertain).toBe(false)
  expect(refusalCode(closeError)).toBe("forbidden")
  const tooLarge = vi
    .fn()
    .mockRejectedValue(new NessaRequestTooLargeError("conversation.message", 9))
  const unsent = createConversationApi({ request: tooLarge }, () => "identity")
  const unsentError = await unsent
    .submit(unsent.prepare(conversationId, "hello"))
    .catch((error) => error)
  expect(unsentError.uncertain).toBe(false)
})

it("enforces canonical conversation and UTF-8 byte limits before admission", async () => {
  const request = vi.fn().mockImplementation((_method, params) =>
    Promise.resolve({
      executionId: (params as { executionId: string }).executionId,
      disposition: "queued",
    }),
  )
  const api = createConversationApi({ request }, () => "request")
  expect(() => api.submit(api.prepare("conversation", "hello", []))).toThrow(TypeError)
  expect(() => api.submit(api.prepare(conversationId, "😀".repeat(2049), []))).toThrow(
    TypeError,
  )
  expect(() =>
    api.submit(
      api.prepare(conversationId, "hello", [], [], { executionId: "😀".repeat(65) }),
    ),
  ).toThrow(TypeError)
  expect(() =>
    api.submit(
      api.prepare(conversationId, "hello", [], [], { requestId: "😀".repeat(65) }),
    ),
  ).toThrow(TypeError)
  await expect(
    api.submit(
      api.prepare(conversationId, "😀".repeat(2048), [], [], {
        executionId: "😀".repeat(64),
        requestId: "😀".repeat(64),
      }),
    ),
  ).resolves.toMatchObject({ disposition: "queued" })
  expect(request).toHaveBeenCalledOnce()
})

it("enforces UTF-8 byte limits on server response identities", async () => {
  const request = vi.fn().mockResolvedValue({
    ...view,
    messages: [
      {
        executionId: "😀".repeat(65),
        turn: 0,
        userText: "hello",
        attachments: [],
        files: [],
        parts: [],
        status: "completed",
      },
    ],
  })
  const api = createConversationApi({ request }, () => "request")
  await expect(api.read(conversationId)).rejects.toThrow(
    "Invalid conversation.read answer",
  )
})

it("reorders an immutable full queue and accepts each typed outcome", async () => {
  let finish!: (value: unknown) => void
  const request = vi.fn(
    () =>
      new Promise<unknown>((resolve) => {
        finish = resolve
      }),
  )
  const api = createConversationApi({ request }, () => "reorder-action")
  const order = ["second", "first"]
  const pending = api.reorder(conversationId, order)
  order.reverse()
  expect(request.mock.calls[0]).toEqual([
    "conversation.reorder",
    {
      conversationId: conversationId,
      requestId: "reorder-action",
      executionIds: ["second", "first"],
    },
    asLongAsAStart,
  ])
  finish({ requestId: "reorder-action", outcome: "applied" })
  expect(await pending).toEqual({ requestId: "reorder-action", outcome: "applied" })
  for (const outcome of ["unchanged", "queue_changed", "priority_conflict"]) {
    const next = api.reorder(conversationId, [])
    finish({ requestId: "reorder-action", outcome })
    expect(await next).toEqual({ requestId: "reorder-action", outcome })
  }
})
it("rejects invalid queue orders locally and never retries uncertain reorder", async () => {
  const request = vi.fn().mockRejectedValue(new Error("ack lost"))
  const api = createConversationApi({ request }, () => "action")
  for (const order of [
    ["same", "same"],
    [""],
    Array.from({ length: 65 }, (_, i) => `e-${i}`),
  ]) {
    await expect(api.reorder(conversationId, order)).rejects.toBeInstanceOf(TypeError)
  }
  expect(request).not.toHaveBeenCalled()
  const error = await api
    .reorder(conversationId, ["first"])
    .catch((error: unknown) => error)
  expect(error).toBeInstanceOf(NessaConversationControlError)
  expect(error).not.toHaveProperty("retry")
  expect(request).toHaveBeenCalledTimes(1)
})
it("rejects reorder acknowledgements with wrong action or unknown outcome", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "action")
  for (const receipt of [
    { requestId: "other", outcome: "applied" },
    { requestId: "action", outcome: "partial" },
  ]) {
    request.mockResolvedValueOnce(receipt)
    await expect(api.reorder(conversationId, [])).rejects.toBeInstanceOf(
      NessaConversationControlError,
    )
  }
})
it.each([
  ["a blank name", ""],
  ["a name over 32 bytes in ASCII", "x".repeat(33)],
  ["a name over 32 bytes in emoji", "\u{1f600}".repeat(9)],
])(
  "hands %s to the gateway to refuse, rather than throwing out of the call",
  async (_case, agent) => {
    // The agent is usually remembered rather than typed, so a bad one used to
    // throw a bare TypeError before `mutate` was entered and fail every command
    // of the launch with no reason and no retry. The gateway refuses a name it
    // does not run, and that refusal is what the caller gets.
    const request = vi
      .fn()
      .mockRejectedValueOnce(
        new NessaRpcError(
          "agent_not_configured",
          "no runtime",
          undefined,
          undefined,
          "no",
        ),
      )
      .mockResolvedValueOnce({ conversationId })
    const api = createConversationApi({ request }, () => "identity")
    const error = await api.create({ conversationId, agent }).catch((error) => error)
    expect(error).toBeInstanceOf(NessaConversationMutationError)
    expect(error.uncertain).toBe(false)
    expect(error.message).toContain("agents.runtimes")
    expect(request.mock.calls[0][1]).toEqual({
      conversationId,
      requestId: "identity",
      agent,
    })
    // The same command, unchanged, is what a retry sends.
    expect(await error.retry()).toEqual({ conversationId })
    expect(request.mock.calls[1]).toEqual(request.mock.calls[0])
  },
)
it("sends a usable agent name as the creation's own parameter", async () => {
  const request = vi.fn().mockResolvedValue({ conversationId })
  const api = createConversationApi({ request }, () => "identity")
  expect(await api.create({ conversationId, agent: "codex" })).toEqual({
    conversationId,
  })
  expect(request.mock.calls[0][1]).toEqual({
    conversationId,
    requestId: "identity",
    agent: "codex",
  })
  // Omitted stays omitted: the gateway's default is not a name the client invents.
  await api.create({ conversationId })
  expect(request.mock.calls[1][1]).toEqual({ conversationId, requestId: "identity" })
})

const image = {
  digest: `sha256:${"ab".repeat(32)}`,
  mimeType: "image/png",
  size: 3,
} as const
function queued() {
  return vi.fn(async (_method: string, params: unknown) => ({
    executionId: (params as { executionId: string }).executionId,
    disposition: "queued",
  }))
}
it("sends an image-only message, and steers with images the same way", async () => {
  const request = queued()
  const api = createConversationApi({ request }, () => "id")
  await api.submit(api.prepare(conversationId, "", [image]))
  await api.submit(api.prepare(conversationId, "  ", [image], [], { mode: "steering" }))
  const command = { conversationId, executionId: "id", requestId: "id", files: [] }
  expect(request.mock.calls).toEqual([
    ["conversation.send", { ...command, text: "", attachments: [image] }],
    ["conversation.steer", { ...command, text: "  ", attachments: [image] }],
  ])
})
it("says a spoken message was spoken, and says nothing of a typed one", async () => {
  const request = queued()
  const api = createConversationApi({ request }, () => "id")
  await api.submit(api.prepare(conversationId, "said aloud", [], [], { spoken: true }))
  await api.submit(api.prepare(conversationId, "typed", [], [], { spoken: false }))
  const command = {
    conversationId,
    executionId: "id",
    requestId: "id",
    attachments: [],
    files: [],
  }
  expect(request.mock.calls).toEqual([
    ["conversation.send", { ...command, text: "said aloud", spoken: true }],
    ["conversation.send", { ...command, text: "typed" }],
  ])
})
it("sends a message that only points at files, and refuses a path it could not carry", () => {
  const request = queued()
  const api = createConversationApi({ request }, () => "id")
  const file = { path: "/Users/ada/report (final).pdf" }
  const command = { conversationId, executionId: "id", requestId: "id", attachments: [] }

  // A file alone is a whole message; the path travels and nothing else does.
  void api.submit(api.prepare(conversationId, "", [], [file]))
  expect(request.mock.calls).toEqual([
    ["conversation.send", { ...command, text: "", files: [file] }],
  ])

  // Refused here, before anything is sent, for every path the gateway's own
  // rule would refuse on arrival.
  for (const path of [
    "report.pdf",
    "~/report.pdf",
    "/Users/ada/a\nb.pdf",
    "/Users/ada/a\u0000b.pdf",
    `/${"a".repeat(4096)}`,
    // Parts that would not survive being written as a URI: dropped, or
    // resolved away, either way naming a path nobody wrote.
    "//Users/ada/report.pdf",
    "/Users//ada/report.pdf",
    "/Users/ada/",
    "/Users/ada/..",
    "/Users/../etc/passwd",
    "/Users/./ada/report.pdf",
    // C1 controls, and the delete character. The gateway refuses these with
    // `char::is_control`; the client used to accept them and leave it to answer
    // `invalid_request`, whose panel sentence is deliberately empty on the
    // grounds that the client already spoke — so nothing was said at all.
    "/Users/ada/rep\u0085rt.pdf",
    "/Users/ada/rep\u0090rt.pdf",
    "/Users/ada/rep\u009frt.pdf",
    "/Users/ada/rep\u007frt.pdf",
  ])
    expect(() => api.submit(api.prepare(conversationId, "look", [], [{ path }]))).toThrow(
      TypeError,
    )
  // And the ordinary names next to them still go: a leading dot, a name of
  // three dots, a colon, and a percent sign.
  for (const path of [
    "/Users/ada/.zshrc",
    "/Users/ada/...",
    "/Users/ada/2026-09-20 10:30.txt",
    "/Users/ada/100% done.pdf",
  ])
    expect(() =>
      api.submit(api.prepare(conversationId, "look", [], [{ path }])),
    ).not.toThrow()
  expect(() =>
    api.submit(
      api.prepare(
        conversationId,
        "look",
        [],
        [{ path: "/a.pdf", name: "a.pdf" } as never],
      ),
    ),
  ).toThrow(TypeError)
  expect(() =>
    api.submit(
      api.prepare(
        conversationId,
        "look",
        [],
        Array.from({ length: 11 }, (_, index) => ({ path: `/${index}.pdf` })),
      ),
    ),
  ).toThrow(TypeError)
  expect(request.mock.calls).toHaveLength(5)
})
it("retries with the images it was given, whatever the caller did to its list since", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("connection lost"))
    .mockResolvedValueOnce({ executionId: "execution", disposition: "queued" })
  const api = createConversationApi({ request }, () => "unused")
  const attachments: { digest: string; mimeType: "image/png"; size: number }[] = [
    { ...image },
  ]
  const error = await api
    .submit(
      api.prepare(conversationId, "look", attachments, [], { executionId: "execution" }),
    )
    .catch((error) => error)
  attachments[0]!.size = 4
  attachments.push({ ...image })
  await error.retry()
  expect(request.mock.calls[1]).toEqual(request.mock.calls[0])
  expect(request.mock.calls[1][1].attachments).toEqual([image])
})
it("refuses a message the gateway would refuse, before admission", async () => {
  const request = queued()
  const api = createConversationApi({ request }, () => "id")
  const refused: [string, unknown][] = [
    ["", []],
    ["   ", []],
    ["😀".repeat(2049), [image]],
    ["hello", [{ ...image, digest: image.digest.toUpperCase() }]],
    ["hello", [{ ...image, mimeType: "image/svg+xml" }]],
    ["hello", [{ ...image, size: 0 }]],
    // `ImageAttachment.size` maximum in the schema is 5242880.
    ["hello", [{ ...image, size: 5_242_881 }]],
    ["hello", [{ ...image, bytes: "AAAA" }]],
    ["hello", Array.from({ length: 11 }, () => image)],
    ["hello", Array.from({ length: 3 }, () => ({ ...image, size: 4 * 1024 * 1024 }))],
    // Omitted is a message of text alone, so the text still has to say something.
    ["", undefined],
    ["hello", "not a list"],
  ]
  for (const [text, attachments] of refused)
    expect(() =>
      api.submit(api.prepare(conversationId, text, attachments as never)),
    ).toThrow(TypeError)
  expect(request).not.toHaveBeenCalled()
  await api.submit(
    api.prepare(
      conversationId,
      "hello",
      Array.from({ length: 10 }, () => ({ ...image, size: 1024 * 1024 })),
    ),
  )
  // And a message of text alone needs no list at all.
  await api.submit(api.prepare(conversationId, "hello"))
  expect(request).toHaveBeenCalledTimes(2)
})

it("accepts an image of exactly the schema's maximum size", async () => {
  const request = queued()
  await createConversationApi({ request }, () => "id").submit(
    createConversationApi({ request }, () => "id").prepare(conversationId, "", [
      { ...image, size: 5_242_880 },
    ]),
  )
  expect(request).toHaveBeenCalledOnce()
})

it.each([
  "invalid_request",
  "agent_not_configured",
  "image_input_unsupported",
  "attachment_not_found",
  "attachment_unavailable",
  "conversation_not_found",
  "conversation_capacity",
  // The gateway cannot read this conversation's saved state and caches that,
  // so it answers without opening an agent at all. It had been left out of the
  // list this used to be, which reported it as uncertain and made two
  // sentences the panel had written for it unreachable; the list is a total
  // `switch` now, so the next code has to be answered rather than forgotten.
  "conversation_state_unreadable",
] as const)(
  "knows %s was decided before admission, for send and steer alike",
  async (code) => {
    // The message names a different code: only the typed code is read.
    const request = vi
      .fn()
      .mockRejectedValue(
        new NessaRpcError(code, "temporarily_unavailable", undefined, undefined, "no"),
      )
    const api = createConversationApi({ request }, () => "id")
    for (const mode of ["queued", "steering"] as const) {
      const error = await api
        .submit(api.prepare(conversationId, "look", [image], [], { mode }))
        .catch((error) => error)
      expect(error).toBeInstanceOf(NessaConversationMutationError)
      expect(error).toMatchObject({ uncertain: false, code })
    }
  },
)

it.each([
  // Also what a supervising task reports after losing work it had admitted.
  "temporarily_unavailable",
  "conversation_storage_unavailable",
  "audit_unavailable",
  "agent_operation_failed",
  "submission_conflict",
  "a_code_nobody_taught_this_client",
])("leaves %s uncertain: nothing proves the message was not admitted", async (code) => {
  const request = vi
    .fn()
    .mockRejectedValue(new NessaRpcError(code, "attachment_not_found"))
  const error = await createConversationApi({ request }, () => "id")
    .submit(
      createConversationApi({ request }, () => "id").prepare(conversationId, "look", [
        image,
      ]),
    )
    .catch((error) => error)
  // The code is still reported when this client knows it; what it does not
  // report is that the message was refused.
  expect(error).toMatchObject({ uncertain: true })
})

it("does not read a rejection out of an error that is not the gateway's answer", async () => {
  const request = vi.fn().mockRejectedValue(new Error("attachment_not_found"))
  const error = await createConversationApi({ request }, () => "id")
    .submit(
      createConversationApi({ request }, () => "id").prepare(conversationId, "look", [
        image,
      ]),
    )
    .catch((error) => error)
  expect(error).toMatchObject({ uncertain: true, code: undefined })
})

const summary = {
  conversationId,
  title: "Flights to Lisbon",
  preview: "Done. Confirmation K7Q2PX is in your inbox.",
  createdAtMs: 1790200000000,
  updatedAtMs: 1790200300000,
  running: false,
  archived: false,
}

it("lists conversations with an empty request and keeps what the gateway has not got as null", async () => {
  const request = vi.fn().mockResolvedValue({
    conversations: [
      summary,
      {
        ...summary,
        conversationId: "00000000-0000-4000-8000-000000000002",
        title: null,
        preview: null,
        running: true,
        archived: false,
      },
    ],
    complete: false,
    serverNowMs: 0,
  })
  const api = createConversationApi({ request }, () => "id")
  const listed = await api.list()
  // Whether the bound cut the list is the gateway's to say, and is kept.
  expect(listed.complete).toBe(false)
  expect(request).toHaveBeenCalledWith("conversation.list", {})
  // Asking for archived conversations and being answered with others is a list
  // that contradicts its own request.
  await expect(api.list({ archived: true })).rejects.toThrow(/archived filter/)
  expect(request).toHaveBeenLastCalledWith("conversation.list", { archived: true })
  expect(
    listed.conversations.map((row) => [row.title, row.preview, row.running]),
  ).toEqual([
    ["Flights to Lisbon", "Done. Confirmation K7Q2PX is in your inbox.", false],
    [null, null, true],
  ])
})

it("refuses a list row outside the schema, or one conversation listed twice", async () => {
  const invalidRows = [
    { ...summary, title: "" },
    { ...summary, preview: "x".repeat(513) },
    { ...summary, conversationId: "not-a-uuid" },
    { ...summary, updatedAtMs: -1 },
    { ...summary, running: "no" },
    { ...summary, archived: undefined },
    { ...summary, unread: 2 },
  ]
  for (const row of invalidRows) {
    const api = createConversationApi(
      {
        request: vi
          .fn()
          .mockResolvedValue({ conversations: [row], complete: true, serverNowMs: 0 }),
      },
      () => "id",
    )
    await expect(api.list()).rejects.toThrow(/conversation/i)
  }
  const twice = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        conversations: [summary, summary],
        complete: true,
        serverNowMs: 0,
      }),
    },
    () => "id",
  )
  await expect(twice.list()).rejects.toThrow(/conversationId/)
  const overBound = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        conversations: Array.from({ length: 501 }, (_, index) => ({
          ...summary,
          conversationId: `00000000-0000-4000-8000-${String(index).padStart(12, "0")}`,
        })),
        complete: false,
        serverNowMs: 0,
      }),
    },
    () => "id",
  )
  await expect(overBound.list()).rejects.toThrow(/conversations/)
  // A list that does not say whether it is whole cannot be read as either.
  for (const complete of [undefined, "yes"]) {
    const unsaid = createConversationApi(
      { request: vi.fn().mockResolvedValue({ conversations: [summary], complete }) },
      () => "id",
    )
    await expect(unsaid.list()).rejects.toThrow("Invalid conversation.list answer")
  }
})

it("keeps the channel a listed conversation is in, and refuses one the schema cannot name", async () => {
  const inChannel = { ...summary, channelId: "ch_abcdefgh27" }
  const api = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        conversations: [inChannel],
        complete: true,
        serverNowMs: 0,
      }),
    },
    () => "id",
  )
  expect((await api.list()).conversations).toEqual([inChannel])
  for (const channelId of ["default", "ch_bad", 7]) {
    const refused = createConversationApi(
      {
        request: vi.fn().mockResolvedValue({
          conversations: [{ ...summary, channelId }],
          complete: true,
          serverNowMs: 0,
        }),
      },
      () => "id",
    )
    await expect(refused.list(), String(channelId)).rejects.toThrow(/channelId/)
  }
})

it("keeps an agent's ask on its row, and refuses one past the schema's bounds", async () => {
  const choiceDetailBytes =
    productShape("OwnerAskChoice")?.properties?.detail?.["x-utf8MaxBytes"] ?? 0
  const ask = {
    askId: "0123456789abcdef0123456789abcdef",
    question: "Ship the Safari fix?",
    choices: [
      { label: "Ship", consequence: "It goes out today." },
      { label: "Wait", consequence: "It waits for Monday." },
    ],
    recommended: 0,
    reason: "Every check passed.",
    askedAtMs: 5,
  }
  const listing = (row: object) =>
    createConversationApi(
      {
        request: vi
          .fn()
          .mockResolvedValue({ conversations: [row], complete: true, serverNowMs: 0 }),
      },
      () => "id",
    )
  expect((await listing({ ...summary, ask }).list()).conversations).toEqual([
    { ...summary, ask },
  ])
  const shown = { ...ask, shownAtMs: 7 }
  expect((await listing({ ...summary, ask: shown }).list()).conversations).toEqual([
    { ...summary, ask: shown },
  ])
  for (const [name, bad] of [
    ["one choice", { ...ask, choices: [ask.choices[0]] }],
    ["the same label twice", { ...ask, choices: [ask.choices[0], ask.choices[0]] }],
    ["a recommendation past the choices", { ...ask, recommended: 2 }],
    ["a long question", { ...ask, question: "x".repeat(161) }],
    ["a key that is not one", { ...ask, askId: "ask" }],
    ["an unknown field", { ...ask, extra: true }],
    [
      "a choice write-up past its bound",
      {
        ...ask,
        choices: [
          { ...ask.choices[0], detail: "d".repeat(choiceDetailBytes + 1) },
          ask.choices[1],
        ],
      },
    ],
    [
      "a blank choice write-up",
      { ...ask, choices: [{ ...ask.choices[0], detail: " " }, ask.choices[1]] },
    ],
    [
      "an access past the modes",
      { ...ask, access: { mode: "ask", grants: ["a", "b", "c"] } },
    ],
    [
      "an access with two lines",
      { ...ask, access: { mode: "full", grants: ["a", "b"] } },
    ],
    [
      "an access with an empty line",
      { ...ask, access: { mode: "full", grants: ["a", "", "c"] } },
    ],
    [
      "an access with an unknown field",
      { ...ask, access: { mode: "full", grants: ["a", "b", "c"], extra: 1 } },
    ],
  ] as const)
    await expect(listing({ ...summary, ask: bad }).list(), name).rejects.toThrow()
  // An access request keeps its mode and its three lines.
  const access = { ...ask, access: { mode: "full", grants: ["a", "b", "c"] } }
  expect((await listing({ ...summary, ask: access }).list()).conversations).toEqual([
    { ...summary, ask: access },
  ])
  // In a group's conversation the ask names the person it is for.
  const forOne = { ...ask, askedOf: "person-b" }
  expect((await listing({ ...summary, ask: forOne }).list()).conversations).toEqual([
    { ...summary, ask: forOne },
  ])

  const detailed = {
    ...ask,
    summary: "The Safari export fix.",
    autoPick: "allowed",
    choices: [
      {
        ...ask.choices[0],
        undo: "easy",
        effort: "small",
        pros: ["Fixed today"],
        cons: [],
        detail: "Ships now.\n\n```mermaid\nflowchart LR\n  a --> b\n```",
      },
      { ...ask.choices[1], undo: "no", cons: ["A weekend broken", "Users wait"] },
    ],
  }
  expect((await listing({ ...summary, ask: detailed }).list()).conversations).toEqual([
    { ...summary, ask: detailed },
  ])
  const choice = (extra: object) => ({
    ...detailed,
    choices: [{ ...ask.choices[0], ...extra }, ask.choices[1]],
  })
  for (const [name, bad] of [
    ["an empty summary", { ...detailed, summary: "" }],
    ["a long summary", { ...detailed, summary: "x".repeat(201) }],
    ["an unknown auto-pick", { ...detailed, autoPick: "sometimes" }],
    ["an unknown undo", choice({ undo: "maybe" })],
    ["an unknown effort", choice({ effort: "huge" })],
    ["three pros", choice({ pros: ["a", "b", "c"] })],
    ["a long con", choice({ cons: ["x".repeat(121)] })],
    ["an empty pro", choice({ pros: [""] })],
    ["a pro that is not text", choice({ pros: [1] })],
  ] as const)
    await expect(listing({ ...summary, ask: bad }).list(), name).rejects.toThrow()
})

it("reads the caller's helper settings, and refuses a wait out of bounds", async () => {
  const flags = {
    screen: true,
    sendBack: false,
    easyChoices: "helper",
    easyAfterSeconds: 3600,
    askWhy: true,
    ruleQuestions: true,
  }
  const kept = { defaults: flags, rev: 4 }
  const request = vi.fn().mockResolvedValue(kept)
  const api = createConversationApi({ request }, () => "unused")
  await expect(api.decisionHelperSettings()).resolves.toEqual(kept)
  await expect(api.decisionHelperSettings("payments")).resolves.toEqual(kept)
  expect(request.mock.calls).toEqual([
    ["decision.helperSettings", {}],
    ["decision.helperSettings", { projectId: "payments" }],
  ])
  await expect(api.decisionHelperSettings("")).rejects.toThrow(TypeError)
  for (const bad of [
    { easyAfterSeconds: 59 },
    { easyAfterSeconds: 86_401 },
    { easyAfterSeconds: 90.5 },
    { easyChoices: "always" },
  ]) {
    request.mockResolvedValueOnce({ defaults: { ...flags, ...bad }, rev: 4 })
    await expect(api.decisionHelperSettings(), JSON.stringify(bad)).rejects.toThrow()
    request.mockResolvedValueOnce({ helper: kept })
    await expect(
      api.setDecisionHelper({
        change: {
          kind: "setEasyChoices",
          easyChoices: "wait",
          easyAfterSeconds: 300,
          ...bad,
        } as never,
        baseRev: 4,
      }),
      JSON.stringify(bad),
    ).rejects.toThrow()
    request.mockReset().mockResolvedValue(kept)
  }
  const { easyChoices: _, ...levelless } = flags
  request.mockResolvedValueOnce({ defaults: levelless, rev: 4 })
  await expect(api.decisionHelperSettings()).rejects.toThrow()
})

it("reads a chat's decisions newest first, and refuses an outcome the ask could not have", async () => {
  const ask = (askId: string) => ({
    askId,
    question: "Ship the Safari fix?",
    choices: [
      { label: "Ship", consequence: "It goes out today." },
      { label: "Wait", consequence: "It waits for Monday." },
    ],
    recommended: 0,
    reason: "Every check passed.",
    askedAtMs: 5,
  })
  const first = "0123456789abcdef0123456789abcdef"
  const second = "fedcba9876543210fedcba9876543210"
  const listed = {
    decisions: [
      {
        ask: ask(second),
        outcome: {
          state: "decided",
          text: "Wait. Monday.",
          choice: 1,
          settledBy: "chat",
          atMs: 9,
        },
      },
      { ask: ask(first), outcome: { state: "replaced", by: second, atMs: 7 } },
    ],
    complete: true,
  }
  const request = vi.fn().mockResolvedValue(listed)
  const api = createConversationApi({ request }, () => "unused")
  await expect(api.decisions(conversationId)).resolves.toEqual(listed)
  expect(request.mock.calls[0]).toEqual(["conversation.decisions", { conversationId }])
  const waiting = { decisions: [{ ask: ask(first) }], complete: false }
  await expect(
    createConversationApi(
      { request: vi.fn().mockResolvedValue(waiting) },
      () => "unused",
    ).decisions(conversationId),
  ).resolves.toEqual(waiting)
  const reading = (decisions: unknown[]) =>
    createConversationApi(
      { request: vi.fn().mockResolvedValue({ decisions, complete: true }) },
      () => "unused",
    ).decisions(conversationId)
  for (const [name, bad] of [
    [
      "a choice past the ask's",
      [{ ask: ask(first), outcome: { state: "decided", text: "?", choice: 2, atMs: 1 } }],
    ],
    [
      "replaced by itself",
      [{ ask: ask(first), outcome: { state: "replaced", by: first, atMs: 1 } }],
    ],
    [
      "a decided one naming a replacement",
      [
        {
          ask: ask(first),
          outcome: { state: "decided", text: "Ship", by: second, atMs: 1 },
        },
      ],
    ],
    ["an unknown state", [{ ask: ask(first), outcome: { state: "skipped", atMs: 1 } }]],
    [
      "an answer past its bound",
      [
        {
          ask: ask(first),
          outcome: { state: "decided", text: "é".repeat(513), atMs: 1 },
        },
      ],
    ],
    ["the same ask twice", [{ ask: ask(first) }, { ask: ask(first) }]],
  ] as const)
    await expect(reading([...bad]), name).rejects.toThrow()
  const unasked = vi.fn()
  await expect(
    createConversationApi({ request: unasked }, () => "unused").decisions("not-a-chat"),
  ).rejects.toThrow()
  expect(unasked).not.toHaveBeenCalled()
})

it("reads auto-pick on a decision, refuses it where it could not be, and pauses it", async () => {
  const first = "0123456789abcdef0123456789abcdef"
  const ask = {
    askId: first,
    question: "Rename the branch?",
    choices: [
      { label: "Rename", consequence: "It matches.", undo: "easy" },
      { label: "Keep", consequence: "It stays." },
    ],
    recommended: 0,
    reason: "It matches the issue.",
    askedAtMs: 5,
    autoPick: "allowed",
  }
  const reading = (decisions: unknown[]) =>
    createConversationApi(
      { request: vi.fn().mockResolvedValue({ decisions, complete: true }) },
      () => "unused",
    ).decisions(conversationId)
  const picked = {
    state: "decided",
    text: "Rename. Picked for you: no answer in 5 minutes.",
    choice: 0,
    settledBy: "auto_pick",
    atMs: 9,
  }
  const sentBack = {
    state: "returned",
    reason: "The rule covers it.",
    settledBy: "helper",
    atMs: 4,
  }
  for (const decisions of [
    [{ ask, autoPickDueAtMs: 300_005 }],
    [{ ask, autoPickPaused: true }],
    [{ ask, outcome: picked }],
    [{ ask, outcome: { ...picked, choice: 1, settledBy: "pill" } }],
    [{ ask, outcome: { state: "withdrawn", atMs: 3 } }],
    [{ ask, outcome: sentBack, canShowAnyway: true }],
    [{ ask, outcome: sentBack }],
  ])
    await expect(reading(decisions)).resolves.toEqual({ decisions, complete: true })
  const { autoPick: _, ...unallowed } = ask
  for (const [name, bad] of [
    ["due while paused", [{ ask, autoPickPaused: true, autoPickDueAtMs: 1 }]],
    ["due where not allowed", [{ ask: unallowed, autoPickDueAtMs: 1 }]],
    ["paused when not", [{ ask, autoPickPaused: false }]],
    ["due once decided", [{ ask, outcome: picked, autoPickDueAtMs: 1 }]],
    ["picked not the recommended", [{ ask, outcome: { ...picked, choice: 1 } }]],
    ["picked where not allowed", [{ ask: unallowed, outcome: picked }]],
    ["shown anyway while open", [{ ask, canShowAnyway: true }]],
    ["shown anyway once decided", [{ ask, outcome: picked, canShowAnyway: true }]],
    [
      "shown anyway from a person's return",
      [{ ask, outcome: { ...sentBack, settledBy: "pill" }, canShowAnyway: true }],
    ],
    ["shown anyway when not", [{ ask, outcome: sentBack, canShowAnyway: false }]],
    ["no settler", [{ ask, outcome: { ...picked, settledBy: undefined } }]],
    ["an unknown settler", [{ ask, outcome: { ...picked, settledBy: "robot" } }]],
    [
      "a withdrawal settled",
      [{ ask, outcome: { state: "withdrawn", settledBy: "chat", atMs: 3 } }],
    ],
    [
      "a replacement picked",
      [
        {
          ask,
          outcome: {
            state: "replaced",
            by: "f".repeat(32),
            settledBy: "auto_pick",
            atMs: 1,
          },
        },
      ],
    ],
  ] as const)
    await expect(reading([...bad]), name).rejects.toThrow()

  const request = vi.fn().mockResolvedValue({ applied: true })
  const api = createConversationApi({ request }, () => "unused")
  await expect(api.pauseAutoPick(conversationId, first, true)).resolves.toBe(true)
  expect(request.mock.calls).toEqual([
    ["conversation.pauseAutoPick", { conversationId, askId: first, paused: true }],
  ])
  request.mockResolvedValueOnce({ applied: "yes" })
  await expect(api.pauseAutoPick(conversationId, first, false)).rejects.toThrow()
  await expect(api.pauseAutoPick(conversationId, "ask", false)).rejects.toThrow()
  await expect(api.pauseAutoPick("not-a-chat", first, false)).rejects.toThrow()
  expect(request).toHaveBeenCalledTimes(2)
})

const observeCursor = {
  incarnation: "a".repeat(32),
  boundary: "9",
  creation: "10",
  id: conversationId,
}

it("observes one catalogue page and keeps an unfinished page unfinished", async () => {
  const request = vi
    .fn()
    .mockResolvedValueOnce({
      conversations: [summary],
      complete: false,
      cursor: observeCursor,
    })
    .mockResolvedValueOnce({ conversations: [summary], complete: false })
    .mockResolvedValue({ conversations: [summary], complete: true })
  const api = createConversationApi({ request }, () => "id")
  const page = await api.observe({ cursor: observeCursor })
  expect(page.complete).toBe(false)
  expect(page.cursor).toEqual(observeCursor)
  expect(request).toHaveBeenCalledWith("conversation.observe", { cursor: observeCursor })
  const unfinished = await api.observe()
  expect(unfinished.complete).toBe(false)
  expect(unfinished.cursor).toBeUndefined()
  expect(request).toHaveBeenLastCalledWith("conversation.observe", {})
  await expect(api.observe({ archived: true })).rejects.toThrow(/archived filter/)
})

it("echoes the owner a walk's cursor names, so the next page is that group's catalogue", async () => {
  const groupCursor = { ...observeCursor, owner: { kind: "group" as const, id: "team" } }
  const request = vi
    .fn()
    .mockResolvedValue({ conversations: [], complete: false, cursor: groupCursor })
  const api = createConversationApi({ request }, () => "id")
  const page = await api.observe({ cursor: groupCursor })
  expect(page.cursor).toEqual(groupCursor)
  expect(request).toHaveBeenCalledWith("conversation.observe", { cursor: groupCursor })
  await expect(
    api.observe({
      cursor: { ...observeCursor, owner: { kind: "team" as "group", id: "x" } },
    }),
  ).rejects.toThrow(/observe cursor/)
})

it("refuses an observation page past the catalogue bound, or a cursor that does not advance as a decimal", async () => {
  const over = createConversationApi(
    {
      request: vi.fn().mockResolvedValue({
        conversations: Array.from(
          { length: bounds.maxCataloguePageEntries + 1 },
          (_, index) => ({
            ...summary,
            conversationId: `00000000-0000-4000-8000-${String(index).padStart(12, "0")}`,
          }),
        ),
        complete: false,
        cursor: observeCursor,
      }),
    },
    () => "id",
  )
  await expect(over.observe()).rejects.toThrow(/conversations/)
  const request = vi.fn().mockResolvedValue({ conversations: [], complete: true })
  const api = createConversationApi({ request }, () => "id")
  await expect(
    api.observe({ cursor: { ...observeCursor, creation: "01" } }),
  ).rejects.toThrow(/cursor/i)
  expect(request).not.toHaveBeenCalled()
  await expect(api.observe({ cursor: observeCursor })).resolves.toMatchObject({
    complete: true,
  })
})

it("reads a deleted conversation as refused and an unfinished erasure as a delete that happened", async () => {
  const rejecting = (code: string, applied: "no" | "unknown") =>
    createConversationApi(
      {
        request: vi
          .fn()
          .mockRejectedValue(
            new NessaRpcError(code, code, undefined, undefined, applied),
          ),
      },
      () => "action",
    )
  const refused = await rejecting(ConversationErrorCode.ConversationDeleted, "no")
    .close(conversationId)
    .catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(NessaConversationControlError)
  expect((refused as NessaConversationControlError).uncertain).toBe(false)
  const unfinished = await rejecting(
    ConversationErrorCode.ConversationErasureIncomplete,
    "unknown",
  )
    .delete(conversationId)
    .catch((error: unknown) => error)
  expect((unfinished as NessaConversationControlError).code).toBe(
    ConversationErrorCode.ConversationErasureIncomplete,
  )
  expect((unfinished as NessaConversationControlError).uncertain).toBe(true)
})

it("reads a view's title as the gateway's, null before anything was said, and refuses an empty one", async () => {
  const reading = (title: unknown) =>
    createConversationApi(
      { request: vi.fn().mockResolvedValue({ ...view, title }) },
      () => "id",
    ).read(conversationId)
  await expect(reading(null)).resolves.toMatchObject({ title: null })
  await expect(reading("")).rejects.toThrow(/title/)
  await expect(reading("😀".repeat(65))).rejects.toThrow(/title/)
  await expect(reading(undefined)).rejects.toThrow(/title/)
})

it("waits as long as each command may take, and no longer for the others", async () => {
  const request = vi.fn(
    async (_method: string, params: unknown, _deadline?: unknown) => ({
      requestId: (params as { requestId: string }).requestId,
      applied: true,
    }),
  )
  const api = createConversationApi({ request }, () => "action")
  await api.delete(conversationId)
  await api.close(conversationId)
  await api.archive(conversationId)
  expect(request.mock.calls.map((call) => call[2])).toEqual([
    { atLeastMs: longestWait("conversation.delete", {}) },
    asLongAsAStart,
    undefined,
  ])
})

const note = {
  messageId: "2f1d1c1e-3b7a-4c7e-9a51-0c1e2d3f4a5b",
  text: "Use the May fares",
  acceptedAtMs: 1_700_000_000_000,
  delivery: "next_turn",
  deliveryState: "assigned",
  executionId: "run-2",
  afterExecutionId: "run-1",
  author: { kind: "grant", surface: "phone" },
} as const

it("leaves a note under a stable request and retries it as the same note", async () => {
  const receipt = {
    requestId: "note-1",
    messageId: note.messageId,
    acceptedAtMs: note.acceptedAtMs,
    deliveryState: "pending",
  }
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("connection lost"))
    .mockResolvedValue(receipt)
  const api = createConversationApi({ request }, () => "generated")
  const failure = await api
    .message(conversationId, "Use the May fares", "next_turn", { requestId: "note-1" })
    .catch((error: unknown) => error)
  expect(failure).toBeInstanceOf(NessaConversationMutationError)
  await expect(
    (failure as NessaConversationMutationError<unknown>).retry(),
  ).resolves.toEqual(receipt)
  expect(request).toHaveBeenCalledTimes(2)
  for (const call of request.mock.calls)
    expect(call).toEqual([
      "conversation.message",
      {
        conversationId,
        requestId: "note-1",
        text: "Use the May fares",
        delivery: "next_turn",
      },
      asLongAsAStart,
    ])
  // A generated request identity when none is given.
  await api.message(conversationId, "fyi", "record_only").catch(() => undefined)
  expect(request.mock.calls[2][1]).toMatchObject({
    requestId: "generated",
    delivery: "record_only",
  })
})

it("refuses a note outside its bounds before anything is sent", () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "generated")
  for (const text of ["", "  \n", "x".repeat(8193)])
    expect(() => api.message(conversationId, text, "next_turn")).toThrow(TypeError)
  expect(() =>
    api.message(conversationId, "x", "later" as unknown as "next_turn"),
  ).toThrow(TypeError)
  expect(() => api.message("not-a-uuid", "x", "record_only")).toThrow(TypeError)
  expect(request).not.toHaveBeenCalled()
})

it("accepts a note receipt only for its request and with a coherent state", async () => {
  const base = {
    requestId: "note-1",
    messageId: note.messageId,
    acceptedAtMs: note.acceptedAtMs,
  }
  for (const valid of [
    { ...base, deliveryState: "recorded" },
    { ...base, deliveryState: "pending" },
    { ...base, deliveryState: "assigned", executionId: "run-2" },
    { ...base, deliveryState: "retired", retiredReason: "permission_lost" },
  ]) {
    const api = createConversationApi(
      { request: vi.fn().mockResolvedValue(valid) },
      () => "generated",
    )
    await expect(
      api.message(conversationId, "x", "next_turn", { requestId: "note-1" }),
    ).resolves.toEqual(valid)
  }
  for (const invalid of [
    { ...base, requestId: "another", deliveryState: "pending" },
    { ...base, deliveryState: "delivered" },
    { ...base, deliveryState: "assigned" },
    { ...base, deliveryState: "pending", executionId: "run-2" },
    { ...base, deliveryState: "retired" },
    { ...base, deliveryState: "retired", retiredReason: "stale" },
    { ...base, deliveryState: "pending", acceptedAtMs: -1 },
    { ...base, deliveryState: "pending", extra: true },
  ]) {
    const api = createConversationApi(
      { request: vi.fn().mockResolvedValue(invalid) },
      () => "generated",
    )
    await expect(
      api.message(conversationId, "x", "next_turn", { requestId: "note-1" }),
    ).rejects.toBeInstanceOf(NessaConversationMutationError)
  }
})

it("reads where the caller's note stands and refuses a status that contradicts itself", async () => {
  const found = {
    found: true,
    requestId: "note-1",
    messageId: note.messageId,
    acceptedAtMs: note.acceptedAtMs,
    deliveryState: "assigned",
    executionId: "run-2",
  }
  const request = vi.fn().mockResolvedValue(found)
  const api = createConversationApi({ request }, () => "generated")
  await expect(api.messageStatus(conversationId, "note-1")).resolves.toEqual(found)
  expect(request).toHaveBeenCalledWith("conversation.messageStatus", {
    conversationId,
    requestId: "note-1",
  })
  const missing = { found: false, requestId: "note-1" }
  await expect(
    createConversationApi(
      { request: vi.fn().mockResolvedValue(missing) },
      () => "generated",
    ).messageStatus(conversationId, "note-1"),
  ).resolves.toEqual(missing)
  for (const invalid of [
    { ...missing, deliveryState: "pending" },
    { ...found, requestId: "another" },
    { ...found, executionId: undefined },
  ]) {
    await expect(
      createConversationApi(
        { request: vi.fn().mockResolvedValue(invalid) },
        () => "generated",
      ).messageStatus(conversationId, "note-1"),
    ).rejects.toThrow()
  }
  await expect(api.messageStatus(conversationId, "")).rejects.toThrow(TypeError)
})

it("accepts a view's bounded notes and refuses an incoherent one", async () => {
  const read = (notes: unknown[]) =>
    createConversationApi(
      { request: vi.fn().mockResolvedValue({ ...view, notes }) },
      () => "generated",
    ).read(conversationId)
  await expect(read([note])).resolves.toMatchObject({ notes: [note] })
  await expect(read(Array(64).fill(note))).resolves.toBeDefined()
  for (const invalid of [
    Array(65).fill(note),
    [{ ...note, text: "" }],
    [{ ...note, text: "x".repeat(8193) }],
    [{ ...note, deliveryState: "pending" }],
    [{ ...note, author: { kind: "app", surface: "phone" } }],
    [{ ...note, author: { kind: "owner", surface: "" } }],
    [{ ...note, delivery: "later" }],
    [{ ...note, policyRevision: 3 }],
  ])
    await expect(read(invalid)).rejects.toThrow()
  await expect(
    createConversationApi(
      { request: vi.fn().mockResolvedValue({ ...view, notes: undefined }) },
      () => "generated",
    ).read(conversationId),
  ).rejects.toThrow()
})

const credentialId = "device-credential"
const drivePolicy: ConversationToolPolicy = {
  allow: ["Read"],
  deny: [],
}

it("grants, changes and revokes a share under a stable request id", async () => {
  const request = vi.fn(async (method: string, params: unknown) => ({
    requestId: (params as { requestId: string }).requestId,
    applied: true,
    ...(method === "conversation.share" ? { policyRevision: 7 } : {}),
  }))
  const api = createConversationApi({ request }, () => "action")
  const policy = { allow: ["Read"], deny: [] as string[] }
  expect(
    await api.share(conversationId, credentialId, ["read", "comment", "drive"], policy),
  ).toEqual({
    requestId: "action",
    applied: true,
    policyRevision: 7,
  })
  // Changing the caller's own object after the call changes nothing sent.
  policy.allow.push("Write")
  await api.share(conversationId, credentialId, ["read"], undefined, {
    expectedPolicyRevision: 7,
  })
  await api.unshare(conversationId, credentialId, { requestId: "revoke" })
  await api.unshare(conversationId, credentialId, {
    requestId: "revoke-built",
    expectedPolicyRevision: 0,
  })
  expect(request.mock.calls).toEqual([
    [
      "conversation.share",
      {
        conversationId,
        requestId: "action",
        credentialId,
        capabilities: ["read", "comment", "drive"],
        policy: drivePolicy,
      },
    ],
    [
      "conversation.share",
      {
        conversationId,
        requestId: "action",
        credentialId,
        capabilities: ["read"],
        expectedPolicyRevision: 7,
      },
    ],
    ["conversation.unshare", { conversationId, requestId: "revoke", credentialId }],
    [
      "conversation.unshare",
      {
        conversationId,
        requestId: "revoke-built",
        credentialId,
        expectedPolicyRevision: 0,
      },
    ],
  ])
})

it("refuses a malformed share before anything is sent", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "action")
  expect(() => api.share("not-a-uuid", credentialId, ["read"])).toThrow(TypeError)
  expect(() => api.share(conversationId, " ", ["read"])).toThrow(TypeError)
  expect(() => api.share(conversationId, "c".repeat(257), ["read"])).toThrow(TypeError)
  expect(() => api.unshare(conversationId, "")).toThrow(TypeError)
  expect(() =>
    api.share(conversationId, credentialId, ["read"], undefined, { requestId: "" }),
  ).toThrow(TypeError)
  for (const expectedPolicyRevision of [-1, 1.5, Number.NaN, 2 ** 53]) {
    expect(() =>
      api.share(conversationId, credentialId, ["read"], undefined, {
        expectedPolicyRevision,
      }),
    ).toThrow(TypeError)
    expect(() =>
      api.unshare(conversationId, credentialId, { expectedPolicyRevision }),
    ).toThrow(TypeError)
  }
  expect(request).not.toHaveBeenCalled()
})

it("keeps a share's typed refusal and retries it as the same grant", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(
      new NessaRpcError(
        "share_target_not_paired",
        "share_target_not_paired",
        undefined,
        undefined,
        "no",
      ),
    )
    .mockResolvedValueOnce({ requestId: "action", applied: false, policyRevision: 3 })
  const api = createConversationApi({ request }, () => "action")
  const refused = await api
    .share(conversationId, credentialId, ["read", "comment", "drive"], drivePolicy)
    .catch((error: unknown) => error)
  expect(refused).toBeInstanceOf(NessaConversationMutationError)
  const error = refused as NessaConversationMutationError<unknown>
  expect(error.code).toBe(ConversationErrorCode.ShareTargetNotPaired)
  expect(error.uncertain).toBe(false)
  expect(await error.retry()).toEqual({
    requestId: "action",
    applied: false,
    policyRevision: 3,
  })
  expect(request.mock.calls[1]).toEqual(request.mock.calls[0])
})

it("keeps a refusal for a grant changed since its revision as its own code", async () => {
  const request = vi
    .fn()
    .mockRejectedValue(
      new NessaRpcError(
        "share_grant_changed",
        "share_grant_changed",
        undefined,
        undefined,
        "no",
      ),
    )
  const api = createConversationApi({ request }, () => "action")
  for (const call of [
    () =>
      api.share(conversationId, credentialId, ["read"], undefined, {
        expectedPolicyRevision: 2,
      }),
    () => api.unshare(conversationId, credentialId, { expectedPolicyRevision: 2 }),
  ]) {
    const error = (await call().catch(
      (caught: unknown) => caught,
    )) as NessaConversationMutationError<unknown>
    expect(error).toBeInstanceOf(NessaConversationMutationError)
    expect(error.code).toBe(ConversationErrorCode.ShareGrantChanged)
    expect(error.uncertain).toBe(false)
  }
})

it.each([
  ["another request", { requestId: "other", applied: true, policyRevision: 1 }],
  ["no revision", { requestId: "action", applied: true }],
  ["a negative revision", { requestId: "action", applied: true, policyRevision: -1 }],
  [
    "revision 0, which no grant holds",
    { requestId: "action", applied: true, policyRevision: 0 },
  ],
  ["a fractional revision", { requestId: "action", applied: true, policyRevision: 1.5 }],
  [
    "an unknown field",
    { requestId: "action", applied: true, policyRevision: 1, extra: true },
  ],
])("rejects a share answer with %s", async (_name, answer) => {
  const api = createConversationApi(
    { request: vi.fn().mockResolvedValue(answer) },
    () => "action",
  )
  await expect(api.share(conversationId, credentialId, ["read"])).rejects.toThrow(
    NessaConversationMutationError,
  )
})

it("rejects an unshare answer for another request", async () => {
  const api = createConversationApi(
    { request: vi.fn().mockResolvedValue({ requestId: "other", applied: true }) },
    () => "action",
  )
  await expect(api.unshare(conversationId, credentialId)).rejects.toThrow(
    NessaConversationMutationError,
  )
})

const grant = {
  credentialId,
  capabilities: ["read", "comment", "drive"] as const,
  policy: { allow: ["Read"], deny: [] },
  policyRevision: 2,
  grantedAtMs: 1_700_000_000_000,
}

const page = { pageSize: bounds.maxSharePage }

it("lists one page of a conversation's grants within the published bounds", async () => {
  const request = vi.fn().mockResolvedValue({
    changeRevision: 1,
    items: [
      grant,
      {
        credentialId: "phone",
        capabilities: ["read"],
        policyRevision: 1,
        grantedAtMs: 1,
      },
    ],
  })
  const api = createConversationApi({ request }, () => "action")
  expect((await api.shares(conversationId, page)).items).toHaveLength(2)
  expect(request).toHaveBeenCalledWith("conversation.shares", {
    conversationId,
    pageSize: bounds.maxSharePage,
  })
  // A full allow list and a full deny list.
  request.mockResolvedValue({
    changeRevision: 1,
    items: [
      {
        ...grant,
        policy: {
          allow: Array.from({ length: bounds.maxToolPolicyPatterns }, (_, n) => `a${n}`),
          deny: Array.from({ length: bounds.maxToolPolicyPatterns }, (_, n) => `d${n}`),
        },
      },
    ],
  })
  await expect(api.shares(conversationId, page)).resolves.toBeDefined()
  const cursor = { grantedAtMs: grant.grantedAtMs, credentialId: grant.credentialId }
  request.mockResolvedValue({ changeRevision: 1, items: [grant], cursor })
  await api.shares(conversationId, { pageSize: 1, cursor })
  expect(request).toHaveBeenLastCalledWith("conversation.shares", {
    conversationId,
    pageSize: 1,
    cursor,
  })
})

it("refuses a shares answer larger than the page size it asked for", async () => {
  const request = vi.fn().mockResolvedValue({
    changeRevision: 1,
    items: [
      grant,
      {
        credentialId: "phone",
        capabilities: ["read"],
        policyRevision: 1,
        grantedAtMs: 1,
      },
    ],
  })
  const api = createConversationApi({ request }, () => "action")
  await expect(api.shares(conversationId, { pageSize: 1 })).rejects.toThrow(/page/i)
  expect(request).toHaveBeenCalledOnce()
})

it("refuses a page size outside the published bound before sending", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "action")
  await expect(api.shares(conversationId, { pageSize: 0 })).rejects.toThrow(TypeError)
  await expect(
    api.shares(conversationId, { pageSize: bounds.maxSharePage + 1 }),
  ).rejects.toThrow(TypeError)
  expect(request).not.toHaveBeenCalled()
})

it.each([
  ["a repeated grant", { items: [grant, grant] }],
  [
    "a grant at revision 0, which names no grant held",
    { items: [{ ...grant, policyRevision: 0 }] },
  ],
  ["a drive grant without a policy", { items: [{ ...grant, policy: undefined }] }],
  ["a read grant with a policy", { items: [{ ...grant, capabilities: ["read"] }] }],
  [
    "a set that is not one of the three",
    { items: [{ ...grant, capabilities: ["read", "drive"] }] },
  ],
  ["an unknown capability", { items: [{ ...grant, capabilities: ["owner"] }] }],
  [
    "a preset beside patterns",
    { items: [{ ...grant, policy: { preset: "all", allow: ["Read"] } }] },
  ],
  ["an unknown preset", { items: [{ ...grant, policy: { preset: "anything" } }] }],
  ["an empty policy", { items: [{ ...grant, policy: { allow: [], deny: [] } }] }],
  [
    "command hosts, which no policy names any more",
    { items: [{ ...grant, policy: { preset: "all", commandHosts: ["devbox"] } }] },
  ],
  ["an unknown field", { items: [{ ...grant, extra: true }] }],
  ["a negative revision", { items: [{ ...grant, policyRevision: -1 }] }],
  [
    "more grants than a page holds",
    {
      items: Array.from({ length: bounds.maxSharePage + 1 }, (_, n) => ({
        credentialId: `c${n}`,
        capabilities: ["read"],
        policyRevision: 1,
        grantedAtMs: n,
      })),
    },
  ],
  [
    "a cursor when the page is empty",
    { items: [], cursor: { grantedAtMs: 1, credentialId } },
  ],
  [
    "a cursor that is not the page's last grant",
    {
      items: [grant],
      cursor: { grantedAtMs: grant.grantedAtMs, credentialId: "other" },
    },
  ],
  ["no catalogue revision", { items: [grant] }],
  [
    "a catalogue revision that is not a safe integer",
    { items: [grant], changeRevision: 1.5 },
  ],
])("rejects %s in a shares answer", async (name, answer) => {
  const payload =
    name === "no catalogue revision" ? answer : { changeRevision: 1, ...answer }
  const api = createConversationApi(
    { request: vi.fn().mockResolvedValue(payload) },
    () => "action",
  )
  await expect(api.shares(conversationId, page)).rejects.toThrow()
})

it("correlates a model switch and validates its whole acknowledged selection", async () => {
  const selected = {
    requestId: "switch-1",
    model: "claude-haiku-4-5-20251001",
    approvalMode: "ask",
    effect: "subsequentResponses",
  }
  const request = vi.fn().mockResolvedValue(selected)
  const api = createConversationApi({ request }, () => "generated")
  await expect(
    api.setModel(conversationId, selected.model, { requestId: selected.requestId }),
  ).resolves.toEqual(selected)
  expect(request).toHaveBeenCalledExactlyOnceWith(
    "conversation.setModel",
    {
      conversationId,
      requestId: selected.requestId,
      model: selected.model,
    },
    asLongAsAStart,
  )
  for (const bad of [
    { ...selected, requestId: "another-action" },
    { ...selected, model: "another-model" },
    { ...selected, approvalMode: "invented" },
    { ...selected, effect: "immediate" },
  ]) {
    request.mockResolvedValue(bad)
    await expect(
      api.setModel(conversationId, selected.model, { requestId: selected.requestId }),
    ).rejects.toBeInstanceOf(NessaConversationControlError)
  }
})

it("reads all a waiting question asks range by range, and refuses another question's", async () => {
  const key = "0123456789abcdef0123456789abcdef"
  const asked = {
    question: key,
    executionId: "execution",
    questionId: "ask",
    message: '"'.repeat(1024),
    questions: [
      {
        key: "environment",
        prompt: '"'.repeat(1024),
        header: null,
        multiSelect: false,
        freeText: false,
        required: true,
        options: [{ value: "staging", label: '"'.repeat(1024), description: null }],
      },
    ],
  }
  const serve = (value: unknown) => {
    const encoded = new TextEncoder().encode(JSON.stringify(value))
    return vi.fn(async (_method: string, params: unknown) => {
      const { offset, maxBytes } = params as { offset: number; maxBytes: number }
      let binary = ""
      for (const byte of encoded.subarray(offset, offset + maxBytes))
        binary += String.fromCharCode(byte)
      return { offset, totalBytes: encoded.byteLength, data: btoa(binary) }
    })
  }
  const request = serve(asked)
  const api = createConversationApi({ request }, () => "unused")
  await expect(api.questionReview(conversationId, key)).resolves.toEqual(asked)
  expect(request.mock.calls[0]).toEqual([
    "conversation.questionReview",
    { conversationId, question: key, offset: 0, maxBytes: 32_768 },
  ])
  await expect(
    createConversationApi(
      { request: serve({ ...asked, question: "f".repeat(32) }) },
      () => "unused",
    ).questionReview(conversationId, key),
  ).rejects.toThrow("another question")
  const unasked = serve(asked)
  await expect(
    createConversationApi({ request: unasked }, () => "unused").questionReview(
      conversationId,
      "ask",
    ),
  ).rejects.toThrow()
  expect(unasked).not.toHaveBeenCalled()
})

it("reads what a waiting review shows range by range, and refuses one that does not add up", async () => {
  // A review of a 100 KB Write input, of two-byte characters split across ranges.
  const key = "0123456789abcdef0123456789abcdef"
  const review: ConversationPermission = {
    review: key,
    executionId: "execution",
    permissionId: "review",
    toolId: "tool",
    title: "Write",
    toolName: "Write",
    argumentsJson: JSON.stringify({
      file_path: "/tmp/big.txt",
      content: "é".repeat(50_000),
    }),
    origin: { kind: "harness" },
    ask: "tool",
    options: [{ id: "allow", label: "Allow once", effect: "allow", remembers: false }],
  }
  const encode = (value: unknown) => new TextEncoder().encode(JSON.stringify(value))
  const bytes = encode(review)
  const serve = (encoded: Uint8Array) =>
    vi.fn(async (_method: string, params: unknown) => {
      const { offset, maxBytes } = params as { offset: number; maxBytes: number }
      const part = encoded.subarray(offset, offset + maxBytes)
      let binary = ""
      for (const byte of part) binary += String.fromCharCode(byte)
      return { offset, totalBytes: encoded.byteLength, data: btoa(binary) }
    })
  const request = serve(bytes)
  const api = createConversationApi({ request }, () => "unused")
  await expect(api.permissionReview(conversationId, key)).resolves.toEqual(review)
  const asked = request.mock.calls.map((call) => call[1] as Record<string, unknown>)
  expect(asked.length).toBe(Math.ceil(bytes.byteLength / 32_768))
  expect(asked[0]).toEqual({ conversationId, review: key, offset: 0, maxBytes: 32_768 })
  expect(asked.map((each) => each.offset)).toEqual(
    asked.map((_, index) => index * 32_768),
  )
  expect(
    request.mock.calls.every((call) => call[0] === "conversation.permissionReview"),
  ).toBe(true)
  const refused = (encoded: Uint8Array) =>
    createConversationApi({ request: serve(encoded) }, () => "unused").permissionReview(
      conversationId,
      key,
    )
  // Bytes that are not UTF-8, or not JSON, or not a review, are not a review.
  await expect(refused(new Uint8Array([0xff]))).rejects.toThrow()
  await expect(refused(new TextEncoder().encode("{"))).rejects.toThrow()
  await expect(refused(encode({ ...review, options: [] }))).rejects.toThrow()
  await expect(
    refused(encode({ ...review, options: [review.options[0], review.options[0]] })),
  ).rejects.toThrow("repeats an option")
  await expect(refused(encode({ ...review, argumentsComplete: true }))).rejects.toThrow()
  // Another review's whole, under another key, is not the review asked for.
  await expect(refused(encode({ ...review, review: "f".repeat(32) }))).rejects.toThrow(
    "another review",
  )
  // A key that is not one a view lists is not asked for.
  const unasked = serve(bytes)
  await expect(
    createConversationApi({ request: unasked }, () => "unused").permissionReview(
      conversationId,
      "review",
    ),
  ).rejects.toThrow()
  // A read let go is not asked again.
  const stopped = new AbortController()
  stopped.abort()
  await expect(
    createConversationApi({ request: unasked }, () => "unused").permissionReview(
      conversationId,
      key,
      { signal: stopped.signal },
    ),
  ).rejects.toThrow()
  expect(unasked).not.toHaveBeenCalled()
})

it.each([
  [ConversationErrorCode.ModelChangeNotApplied, false],
  [ConversationErrorCode.ModelChangeUncertain, true],
])("retains model refusal certainty for %s", async (code, uncertain) => {
  const cause = new NessaRpcError(
    code,
    code,
    undefined,
    undefined,
    uncertain ? "unknown" : "no",
  )
  const request = vi.fn().mockRejectedValue(cause)
  const api = createConversationApi({ request }, () => "model-control")
  const error = await api
    .setModel(conversationId, "selected-model", { requestId: "original-model-control" })
    .catch((error: unknown) => error)
  expect(error).toBeInstanceOf(NessaConversationControlError)
  expect(error).toMatchObject({
    code,
    uncertain,
    requestId: "original-model-control",
    cause,
  })
  expect(request).toHaveBeenCalledExactlyOnceWith(
    "conversation.setModel",
    {
      conversationId,
      requestId: "original-model-control",
      model: "selected-model",
    },
    asLongAsAStart,
  )
})

const webhookScope = {
  receiver: "00000000-0000-4000-8000-000000000010",
  origin: "synthetic-origin",
  stream: conversationId,
  incarnation: "synthetic-incarnation",
  schema: "records-v1",
  accessEpoch: "epoch-1",
}
const frozenWebhookRequest = "00000000-0000-4000-8000-000000000011"
const resetWebhookReceipt = {
  requestId: frozenWebhookRequest,
  receiptId: "00000000-0000-4000-8000-000000000012",
  scope: webhookScope,
  position: "0",
  appliedAtMs: 1000,
}
it("reads the public owner webhook checkpoint and keeps its frozen reset identity", async () => {
  const following = {
    scope: webhookScope,
    position: "2",
    resetRequired: false,
    requestId: null,
  }
  const frozen = { ...following, resetRequired: true, requestId: frozenWebhookRequest }
  const request = vi.fn().mockResolvedValueOnce(following).mockResolvedValueOnce(frozen)
  const api = createConversationApi({ request }, () => {
    throw new Error("read must not mint an action identity")
  })
  expect(await api.webhookCursor(conversationId, "synthetic-hook")).toEqual(following)
  expect(await api.webhookCursor(conversationId, "synthetic-hook")).toEqual(frozen)
  expect(request).toHaveBeenLastCalledWith("conversation.webhook.cursor", {
    conversationId,
    credentialId: "synthetic-hook",
  })
})
it("refuses contradictory or foreign webhook cursor responses", async () => {
  const valid = {
    scope: webhookScope,
    position: "2",
    resetRequired: false,
    requestId: null,
  }
  for (const response of [
    {
      ...valid,
      scope: { ...webhookScope, stream: "00000000-0000-4000-8000-000000000099" },
    },
    { ...valid, resetRequired: true },
    { ...valid, requestId: frozenWebhookRequest },
    { ...valid, position: "01" },
    { ...valid, position: "18446744073709551616" },
  ]) {
    const api = createConversationApi(
      { request: vi.fn().mockResolvedValue(response) },
      () => "unused",
    )
    await expect(api.webhookCursor(conversationId, "synthetic-hook")).rejects.toThrow(
      TypeError,
    )
  }
})
it("retries an uncertain webhook reset only explicitly and with the original server identity", async () => {
  const request = vi
    .fn()
    .mockRejectedValueOnce(new Error("lost response"))
    .mockResolvedValueOnce(resetWebhookReceipt)
  const api = createConversationApi({ request }, () => {
    throw new Error("reset identity belongs to server capture")
  })
  const failure = await api
    .resetWebhookCursor(conversationId, "synthetic-hook", frozenWebhookRequest)
    .catch((error) => error)
  expect(failure).toBeInstanceOf(NessaConversationMutationError)
  expect(request).toHaveBeenCalledTimes(1)
  expect(await failure.retry()).toEqual(resetWebhookReceipt)
  expect(request).toHaveBeenCalledTimes(2)
  for (const [, params] of request.mock.calls)
    expect(params).toEqual({
      conversationId,
      credentialId: "synthetic-hook",
      requestId: frozenWebhookRequest,
    })
})
it("refuses reset receipts for another request or checkpoint and never invents reset identities", async () => {
  for (const response of [
    { ...resetWebhookReceipt, requestId: "00000000-0000-4000-8000-000000000099" },
    { ...resetWebhookReceipt, position: "1" },
    { ...resetWebhookReceipt, receiptId: frozenWebhookRequest },
    {
      ...resetWebhookReceipt,
      scope: { ...webhookScope, stream: "00000000-0000-4000-8000-000000000099" },
    },
  ]) {
    const api = createConversationApi(
      { request: vi.fn().mockResolvedValue(response) },
      () => "unused",
    )
    await expect(
      api.resetWebhookCursor(conversationId, "synthetic-hook", frozenWebhookRequest),
    ).rejects.toBeInstanceOf(NessaConversationMutationError)
  }
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "unused")
  expect(() =>
    api.resetWebhookCursor(conversationId, "synthetic-hook", "client-generated-text"),
  ).toThrow(TypeError)
  expect(request).not.toHaveBeenCalled()
})

it("requests one separate owner source Head with the passive read deadline", async () => {
  const value = {
    scope: webhookScope,
    position: "2",
    resetRequired: false,
    requestId: null,
    observedSourceHead: {
      scope: { ...webhookScope, incarnation: "replacement" },
      head: "1",
    },
  }
  const request = vi.fn().mockResolvedValue(value)
  const api = createConversationApi({ request }, () => "unused")
  expect(
    await api.webhookCursor(conversationId, "synthetic-hook", {
      includeSourceHead: true,
    }),
  ).toEqual(value)
  expect(request.mock.calls[0][1]).toEqual({
    conversationId,
    credentialId: "synthetic-hook",
    includeSourceHead: true,
  })
  expect(request.mock.calls[0][2].atLeastMs).toBeGreaterThan(0)
})
it("requires an explicit valid requested Head and refuses unsolicited Head fields", async () => {
  const base = {
    scope: webhookScope,
    position: "2",
    resetRequired: false,
    requestId: null,
  }
  for (const observedSourceHead of [
    undefined,
    { scope: webhookScope, head: "01" },
    { scope: { ...webhookScope, receiver: "foreign" }, head: "2" },
  ]) {
    const api = createConversationApi(
      { request: vi.fn().mockResolvedValue({ ...base, observedSourceHead }) },
      () => "unused",
    )
    await expect(
      api.webhookCursor(conversationId, "synthetic-hook", { includeSourceHead: true }),
    ).rejects.toThrow(TypeError)
  }
  const request = vi.fn().mockResolvedValue({
    ...base,
    observedSourceHead: { scope: webhookScope, head: "2" },
  })
  const api = createConversationApi({ request }, () => "unused")
  await expect(
    api.webhookCursor(conversationId, "synthetic-hook", { includeSourceHead: false }),
  ).rejects.toThrow(TypeError)
  expect(request).toHaveBeenCalledWith("conversation.webhook.cursor", {
    conversationId,
    credentialId: "synthetic-hook",
    includeSourceHead: false,
  })
})
it("keeps a channel create pending through cloud preparation without replaying it", async () => {
  const { conversationWorkspaceTimeoutMs } = await import("../domain/method-waits.js")
  const request = vi.fn(
    async (_method: string, _params: unknown, _deadline?: unknown) => ({
      conversationId,
    }),
  )
  const api = createConversationApi({ request }, () => "cloud-create")
  await api.create({ conversationId, channelId: "ch_aaaaaaaaaa" })
  expect(request).toHaveBeenCalledTimes(1)
  expect(request.mock.calls[0]?.[2]).toEqual({
    atLeastMs: conversationWorkspaceTimeoutMs,
  })
})

it("waits for a workspace only when a send says it may have to", async () => {
  const { conversationWorkspaceTimeoutMs } = await import("../domain/method-waits.js")
  const request = vi.fn(
    async (_method: string, _params: unknown, _deadline?: unknown) => ({
      executionId: "execution",
      disposition: "queued",
    }),
  )
  const api = createConversationApi({ request }, () => "request")
  const prepared = () =>
    api.prepare(conversationId, "hi", [], [], { executionId: "execution" })
  await api.submit(prepared(), { waitsOnWorkspace: true })
  await api.submit(prepared())
  expect(request).toHaveBeenCalledTimes(2)
  expect(request.mock.calls[0]?.[2]).toEqual({
    atLeastMs: conversationWorkspaceTimeoutMs,
  })
  expect(request.mock.calls[1]?.[2]).toBeUndefined()
})

it("captures file-only uploads immutably and includes them in the admitted request", async () => {
  const request = vi
    .fn()
    .mockResolvedValue({ executionId: "execution", disposition: "queued" })
  const api = createConversationApi({ request }, () => "request")
  const upload = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "application/pdf",
    size: 12,
    name: "report.pdf",
  }
  const prepared = api.prepare(conversationId, "", [], [], {
    executionId: "execution",
    uploads: [upload],
  })
  upload.name = "changed.pdf"
  expect(prepared.uploads[0]?.name).toBe("report.pdf")
  expect(Object.isFrozen(prepared.uploads[0])).toBe(true)
  await api.submit(prepared)
  expect(request.mock.calls[0]?.[1]).toMatchObject({
    uploads: [{ name: "report.pdf" }],
    attachments: [],
    files: [],
  })
  expect(() =>
    api.prepare(conversationId, "", [], [], {
      uploads: [{ ...upload, name: "../escape" }],
    }),
  ).toThrow("filename")
})

it("keeps a running row's start and plan, and refuses a start on a row that is not running", async () => {
  const running = {
    conversationId: "00000000-0000-4000-8000-000000000001",
    title: null,
    preview: null,
    createdAtMs: 1,
    updatedAtMs: 2,
    running: true,
    runningSinceMs: 5,
    plan: { completed: 1, inProgress: 1, total: 4 },
    archived: false,
  }
  const listed = (row: object) =>
    createConversationApi(
      {
        request: vi
          .fn()
          .mockResolvedValue({ conversations: [row], complete: true, serverNowMs: 9 }),
      },
      () => "id",
    ).list({})
  await expect(listed(running)).resolves.toMatchObject({
    serverNowMs: 9,
    conversations: [
      { runningSinceMs: 5, plan: { completed: 1, inProgress: 1, total: 4 } },
    ],
  })
  await expect(listed({ ...running, running: false })).rejects.toThrow(/runningSinceMs/)
  await expect(
    listed({ ...running, plan: { completed: 3, inProgress: 2, total: 4 } }),
  ).rejects.toThrow(/plan/)
})

it.each(["setModel", "switchAgent"] as const)(
  "uses the settled refusal on %s even after a lost answer",
  async (method) => {
    const code = ConversationErrorCode.ApprovalModeUncertain
    const request = vi.fn()
    const api = createConversationApi({ request }, () => "unused")
    const options = { requestId: "same-selection" }
    const select = () =>
      method === "setModel"
        ? api.setModel(conversationId, "m", options)
        : api.switchAgent(conversationId, "codex", "m", options)
    for (const [details, uncertain] of [
      [{ selectionOutcome: "notApplied" }, false],
      [undefined, true],
      [{ selectionOutcome: "unknown" }, true],
      [{ selectionOutcome: "notApplied", extra: true }, true],
    ] as const) {
      request.mockRejectedValue(
        new NessaRpcError(code, code, details, undefined, uncertain ? "unknown" : "no"),
      )
      await expect(select()).rejects.toMatchObject({ code, uncertain, ...options })
      request.mockRejectedValueOnce(new Error("lost answer"))
      await expect(select()).rejects.toMatchObject({ uncertain: true, ...options })
      await expect(select()).rejects.toMatchObject({ code, uncertain, ...options })
    }
    request.mockRejectedValue(
      new NessaRpcError(code, code, { selectionOutcome: "notApplied" }),
    )
    await expect(api.close(conversationId, options)).rejects.toMatchObject({
      uncertain: true,
    })
  },
)

it("reads and searches a fork and correlates attachment ranges", async () => {
  const request = vi.fn()
  const api = createConversationApi({ request }, () => "generated")
  const rootConversationId = "00000000-0000-4000-8000-000000000002"
  const page = {
    conversationId,
    rootConversationId,
    parentConversationId: rootConversationId,
    omittedTurns: 0,
    turns: [],
  }
  request.mockResolvedValueOnce(page).mockResolvedValueOnce(page)
  expect(
    await api.readTranscript(conversationId, { before: 2, includeTools: true }),
  ).toEqual(page)
  expect(await api.searchTranscript(conversationId, { query: "hello" })).toEqual(page)
  expect(request.mock.calls.map(([method]) => method)).toEqual([
    "conversation.readTranscript",
    "conversation.searchTranscript",
  ])
  await expect(api.readTranscript(conversationId, { limit: 0 })).rejects.toThrow()
  request.mockResolvedValueOnce({ ...page, conversationId: rootConversationId })
  await expect(api.readTranscript(conversationId)).rejects.toThrow()
  const attachmentId = "sha256:" + "a".repeat(64)
  const range = { attachmentId, mimeType: "image/png", size: 2, offset: 1, data: "Ag==" }
  request.mockResolvedValue(range)
  expect(await api.readAttachment(conversationId, { attachmentId, offset: 1 })).toEqual(
    range,
  )
  await expect(
    api.readAttachment(conversationId, { attachmentId, offset: 0 }),
  ).rejects.toThrow()
})

it("checks the target of a session identity read", async () => {
  const identity = {
    conversationId,
    rootConversationId: conversationId,
    model: "selected",
    approvalMode: "ask",
    subagents: [],
    truncated: false,
    ownershipKnown: false,
    guidance: "Use read_transcript",
  }
  const request = vi
    .fn()
    .mockResolvedValueOnce(identity)
    .mockResolvedValueOnce({
      ...identity,
      conversationId: "00000000-0000-4000-8000-000000000002",
    })
  const api = createConversationApi({ request }, () => "generated")
  expect(await api.whoami(conversationId)).toEqual(identity)
  expect(request).toHaveBeenCalledWith("conversation.whoami", { conversationId })
  await expect(api.whoami(conversationId)).rejects.toThrow("for another conversationId")
})

it("sends and validates decision.explain, decision.log, and decision.overview", async () => {
  const askId = "a".repeat(32)
  const explainResult = { askId, reason: "Keep Fridays quiet", explainedAtMs: 2_000 }
  const logResult = {
    rows: [
      {
        askId,
        projectId: "payments",
        conversationId,
        ask: {
          askId,
          question: "Ship Friday?",
          choices: [
            { label: "Ship", consequence: "Fast", undo: "easy" },
            { label: "Wait", consequence: "Safe", undo: "easy" },
          ],
          recommended: 0,
          reason: "Fast",
          askedAtMs: 1_000,
          shownAtMs: 1_000,
        },
        outcome: {
          state: "decided",
          text: "Wait",
          choice: 1,
          settledBy: "pill",
          atMs: 1_500,
        },
        againstRecommendation: true,
        reason: "Keep Fridays quiet",
        explainedAtMs: 2_000,
        changes: [],
        askedAtMs: 1_000,
        shownAtMs: 1_000,
        decidedAtMs: 1_500,
      },
    ],
    cursor: "42",
  }
  const overviewResult = {
    projectId: "payments",
    days: [{ dayMs: 86_400_000, byYou: 1, byHelper: 0 }],
    totals: {
      decided: 1,
      byYou: 1,
      byHelper: 0,
      against: 1,
      sentBack: 0,
      guessed: 0,
      predicted: 0,
      rules: 0,
    },
    projects: [
      {
        projectId: "payments",
        name: "payments",
        totals: {
          decided: 1,
          byYou: 1,
          byHelper: 0,
          against: 1,
          sentBack: 0,
          guessed: 0,
          predicted: 0,
          rules: 0,
        },
        vision: false,
      },
    ],
    recent: [
      {
        askId,
        question: "Ship Friday?",
        answer: "Wait",
        by: "you",
        against: true,
        taught: "Said “Keep Fridays quiet”",
        canShowAnyway: false,
      },
    ],
    proposals: [],
    guesses: [],
    helper: {
      defaults: {
        screen: true,
        sendBack: false,
        easyChoices: "wait" as const,
        easyAfterSeconds: 300,
        askWhy: true,
        ruleQuestions: true,
      },
      rev: 1,
    },
    notes: [],
    truncated: false,
    notesTruncated: false,
  }
  const request = vi
    .fn()
    .mockResolvedValueOnce(explainResult)
    .mockResolvedValueOnce(logResult)
    .mockResolvedValueOnce(overviewResult)
  const api = createConversationApi({ request }, () => "generated")

  await expect(
    api.explainDecision(askId, "  Keep Fridays quiet  ", conversationId),
  ).resolves.toEqual(explainResult)
  expect(request).toHaveBeenNthCalledWith(1, "decision.explain", {
    askId,
    reason: "Keep Fridays quiet",
    conversationId,
  })
  const callsBeforeInvalidExplain = request.mock.calls.length
  await expect(api.explainDecision(askId, "   ")).rejects.toThrow()
  await expect(api.explainDecision(askId, "x".repeat(1025))).rejects.toThrow(TypeError)
  await expect(api.explainDecision(askId, "語".repeat(342))).rejects.toThrow(TypeError)
  await expect(api.explainDecision(askId, "\uD800")).rejects.toThrow(TypeError)
  expect(request).toHaveBeenCalledTimes(callsBeforeInvalidExplain)

  await expect(
    api.decisionLog({ projectId: "payments", cursor: "99", limit: 25 }),
  ).resolves.toEqual(logResult)
  expect(request).toHaveBeenNthCalledWith(2, "decision.log", {
    projectId: "payments",
    cursor: "99",
    limit: 25,
  })
  await expect(api.decisionLog({ limit: 0 })).rejects.toThrow()

  await expect(api.decisionOverview("payments")).resolves.toEqual(overviewResult)
  expect(request).toHaveBeenNthCalledWith(3, "decision.overview", {
    projectId: "payments",
  })
  const callsBeforeInvalidOverview = request.mock.calls.length
  await expect(api.decisionOverview("")).rejects.toThrow(TypeError)
  await expect(api.decisionOverview("a".repeat(129))).rejects.toThrow(TypeError)
  expect(request).toHaveBeenCalledTimes(callsBeforeInvalidOverview)

  for (const name of ["語".repeat(50), "語".repeat(80), "語".repeat(128)]) {
    const cjkOverview = {
      ...overviewResult,
      projects: [{ ...overviewResult.projects[0]!, name }],
    }
    request.mockResolvedValueOnce(cjkOverview)
    await expect(api.decisionOverview("payments")).resolves.toEqual(cjkOverview)
  }

  for (const bad of [
    {
      ...overviewResult,
      projects: [{ ...overviewResult.projects[0]!, name: "" }],
    },
    {
      ...overviewResult,
      projects: [{ ...overviewResult.projects[0]!, name: "a".repeat(129) }],
    },
    {
      ...overviewResult,
      projects: [{ ...overviewResult.projects[0]!, name: "語".repeat(129) }],
    },
    {
      ...overviewResult,
      recent: [{ ...overviewResult.recent[0]!, answer: "" }],
    },
  ]) {
    request.mockResolvedValueOnce(bad)
    await expect(api.decisionOverview("payments")).rejects.toThrow()
  }
})

it("sends project.rules, rule.change, and decision.setHelper with validated params and results", async () => {
  const rule = {
    id: "rul_order",
    projectId: "payments",
    text: "Keep money event order.",
    state: "confirmed" as const,
    rev: 1,
    source: { kind: "manual" as const, label: "Project rule" },
    updatedAtMs: 1_700_000_000_000,
  }
  const rulesResult = {
    projectId: "payments",
    rules: [rule],
    proposals: [],
    truncated: false,
  }
  const changeResult = { projectId: "payments", rule, truncated: false }
  const helperResult = {
    helper: {
      defaults: {
        screen: true,
        sendBack: false,
        easyChoices: "wait" as const,
        easyAfterSeconds: 300,
        askWhy: true,
        ruleQuestions: true,
      },
      own: {
        screen: true,
        sendBack: true,
        easyChoices: "wait" as const,
        easyAfterSeconds: 300,
        askWhy: true,
        ruleQuestions: false,
      },
      rev: 2,
    },
  }
  const queueResult = {
    screening: 1,
    returned: [
      {
        conversationId: "11111111-1111-4111-8111-111111111111",
        askId: "a".repeat(32),
        question: "Use Redis?",
        why: "Already decided.",
        atMs: 1_000,
      },
    ],
    answered: [],
    truncated: false,
  }
  const showAnywayResult = {
    ask: {
      askId: "b".repeat(32),
      question: "Use Redis?",
      choices: [
        { label: "Redis", consequence: "Fast." },
        { label: "Postgres", consequence: "Simple." },
      ],
      recommended: 0,
      reason: "Fast.",
      askedAtMs: 2_000,
      shownAtMs: 2_000,
    },
  }
  const forgetResult = { deleted: true }
  const request = vi
    .fn()
    .mockResolvedValueOnce(rulesResult)
    .mockResolvedValueOnce(changeResult)
    .mockResolvedValueOnce(helperResult)
    .mockResolvedValueOnce(queueResult)
    .mockResolvedValueOnce(showAnywayResult)
    .mockResolvedValueOnce(forgetResult)
  const api = createConversationApi({ request }, () => "generated")

  await expect(
    api.projectRules("payments", {
      ruleId: "rul_order",
      includeHistory: true,
      includeInactive: false,
    }),
  ).resolves.toEqual(rulesResult)
  expect(request).toHaveBeenNthCalledWith(1, "project.rules", {
    projectId: "payments",
    ruleId: "rul_order",
    includeHistory: true,
    includeInactive: false,
  })
  await expect(api.projectRules("")).rejects.toThrow(TypeError)

  await expect(
    api.changeRule({
      projectId: "payments",
      action: "confirm",
      text: "  Keep money event order.  ",
    }),
  ).resolves.toEqual(changeResult)
  expect(request).toHaveBeenNthCalledWith(2, "rule.change", {
    projectId: "payments",
    action: "confirm",
    text: "Keep money event order.",
  })
  await expect(
    api.changeRule({
      projectId: "payments",
      action: "confirm",
      text: "語".repeat(81),
    }),
  ).rejects.toThrow(TypeError)

  await expect(
    api.setDecisionHelper({
      projectId: "payments",
      change: { kind: "set", key: "ruleQuestions", value: false },
      baseRev: 1,
    }),
  ).resolves.toEqual(helperResult)
  expect(request).toHaveBeenNthCalledWith(3, "decision.setHelper", {
    projectId: "payments",
    change: { kind: "set", key: "ruleQuestions", value: false },
    baseRev: 1,
  })
  await expect(
    api.setDecisionHelper({
      change: { kind: "set", key: "ruleQuestions", value: false },
      baseRev: 0,
    }),
  ).rejects.toThrow(TypeError)

  await expect(api.decisionHelperQueue("payments")).resolves.toEqual(queueResult)
  expect(request).toHaveBeenNthCalledWith(4, "decision.helperQueue", {
    projectId: "payments",
  })

  await expect(
    api.showDecisionAnyway("11111111-1111-4111-8111-111111111111", "a".repeat(32)),
  ).resolves.toEqual(showAnywayResult)
  expect(request).toHaveBeenNthCalledWith(5, "decision.showAnyway", {
    conversationId: "11111111-1111-4111-8111-111111111111",
    askId: "a".repeat(32),
  })
  await expect(api.showDecisionAnyway("bad-id", "a".repeat(32))).rejects.toThrow(
    TypeError,
  )

  await expect(api.forgetDecisionNote("note_1")).resolves.toEqual(forgetResult)
  expect(request).toHaveBeenNthCalledWith(6, "decision.forgetNote", { noteId: "note_1" })
  await expect(api.forgetDecisionNote("")).rejects.toThrow(TypeError)
})
