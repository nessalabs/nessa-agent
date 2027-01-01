import { AttachmentResource } from "../../model"
import { expect, it } from "vitest"
import { conversation, textContent, type Turn, type UserTurn } from "../../model"
import { emptyLocalTabs } from "../local-tabs"
import type { ConversationView } from "../view"
import { applyView } from "./apply-view"
import { beginSend, failSend } from "./send-draft"

const view: ConversationView = {
  sessionId: "server",
  artifacts: [],
  notes: [],
  unreadable: [],
  unreadableTruncated: false,
  agent: "claude",
  model: "claude-sonnet-5",
  approvalMode: "ask",
  approvalModes: [
    { id: "ask", name: "Provider asks", description: "Provider asks where required." },
  ],
  title: null,
  revision: "opaque-revision",
  truncated: true,
  queueComplete: true,
  transcriptState: "complete",
  messages: [
    {
      turnId: "run",
      userText: "read",
      attachments: [],
      files: [],
      parts: [
        { offset: 0, kind: "thought", text: "reasoning", toolId: "", noticeId: "" },
        { offset: 1, kind: "text", text: "streaming text", toolId: "", noticeId: "" },
      ],
      status: "running",
    },
  ],
  pending: [
    {
      turnId: "next",
      text: "follow up",
      attachments: [],
      files: [],
      mode: "queued",
    },
  ],
  reviewsWaiting: [],
  questionsWaiting: [],
  permissions: [
    {
      reviewId: "0".repeat(32),
      turnId: "run",
      permissionId: "review",
      toolId: "tool",
      title: "Read",
      toolName: "Read",
      argumentsJson: '{"path":"/exact/path"}',
      origin: { kind: "harness" },
      ask: "tool",
      options: [
        { id: "allow", label: "Allow once", effect: "allow" as const, remembers: false },
        { id: "deny", label: "Deny", effect: "deny" as const, remembers: false },
      ],
    },
  ],
  questions: [],
  tools: [
    {
      turnId: "run",
      input: "",
      details: "",
      toolId: "tool",
      title: "Read",
      kind: "read",
      status: "pending",
    },
  ],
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
}
it("projects exact review and tool targets while preserving the next unsent draft", () => {
  const current = {
    ...conversation("tab"),
    serverConversationId: "server",
    draft: textContent("unsent"),
  }
  const projected = applyView(current, view)
  expect(projected.phase).toBe("streaming")
  expect(projected.draft).toEqual(textContent("unsent"))
  expect(projected.turns[1]).toMatchObject({
    text: "streaming text",
    thought: "reasoning",
    status: "running",
  })
  expect(projected.remote?.permissions).toEqual(view.permissions)
  expect(projected.remote?.tools).toEqual(view.tools)
  expect(projected.remote?.truncated).toBe(true)
})
it("[PANELASK-018|test|the-answer-comes-with-the-message] a message keeps the decision it answered, and takes one that a later view adds", () => {
  const answered = { askId: "0".repeat(32), question: "Which?", options: ["A", "B"] }
  const turnOf = (current: ReturnType<typeof applyView>, more: object) =>
    applyView(current, {
      ...view,
      messages: [{ ...view.messages[0]!, ...more }],
    })
  const plain = turnOf({ ...conversation("tab"), serverConversationId: "server" }, {})
  expect(plain.turns[0]).not.toHaveProperty("answered")
  const given = turnOf(plain, { answered: { ...answered, picked: 1 } })
  expect(given.turns[0]).toMatchObject({ answered: { ...answered, picked: 1 } })
  const again = turnOf(given, { answered: { ...answered, picked: 1 } })
  expect(again.turns[0]).toBe(given.turns[0])
})

it("[PANELASK-019|test|waiting-answer-stays-a-card] an answer that waits in the queue keeps what it answers until its message is there", () => {
  const answered = {
    askId: "0".repeat(32),
    question: "Which?",
    options: ["A"],
    picked: 0,
  }
  const current = {
    ...conversation("tab"),
    serverConversationId: "server",
    turns: [
      {
        id: "sent",
        from: "user" as const,
        turnId: "next",
        receipt: "sending" as const,
        content: textContent("A"),
        sentWhileAsked: answered.askId,
        answered,
      },
    ],
  }
  const waiting = applyView(current, {
    ...view,
    messages: [],
    pending: [{ turnId: "next", text: "A", attachments: [], files: [], mode: "queued" }],
  })
  expect(waiting.turns).toMatchObject([
    { turnId: "next", sentWhileAsked: answered.askId, answered },
  ])
})

it("keeps the plan with the turn that set it, also before the answer has words (CHATVIEW-012)", () => {
  const plan = {
    version: "run/1",
    turnId: "run",
    running: true,
    steps: [{ text: "Read the test", status: "in_progress" as const }],
  }
  const planned = (shown: typeof plan) => ({
    ...view,
    tools: [],
    messages: [{ ...view.messages[0]!, parts: [], plan: shown }],
  })
  const first = applyView(conversation("tab"), planned(plan))
  expect(first.turns[1]).toMatchObject({ from: "assistant", plan })
  const same = applyView(first, planned({ ...plan }))
  expect(same.turns[1]).toBe(first.turns[1])
  const over = applyView(same, planned({ ...plan, running: false }))
  expect(over.turns[1]).toMatchObject({ plan: { running: false } })
})
it("keeps error and status separate from actual assistant text, and handles empty permission views honestly", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    messages: [
      {
        ...view.messages[0]!,
        parts: [
          { offset: 0, kind: "thought", text: "", toolId: "", noticeId: "" },
          { offset: 1, kind: "text", text: "", toolId: "", noticeId: "" },
        ],
        status: "failed",
        error: "Provider failed",
      },
    ],
    pending: [],
    permissions: [],
    questions: [],
    interactionViewError: "Review exceeds safe view limit",
  })
  expect(projected.phase).toBe("idle")
  expect(projected.turns[1]).toMatchObject({
    from: "assistant",
    text: "",
    status: "Provider failed",
  })
  expect(projected.remote?.permissions).toEqual([])
  expect(projected.remote?.interactionViewError).toBe("Review exceeds safe view limit")
})

it("keeps a question while the view lists it and drops it when a later view does not", () => {
  const question = {
    questionSetId: "0".repeat(32),
    turnId: "run",
    questionId: "place",
    message: "Where should this land?",
    questions: [],
  }
  const shown = applyView(conversation("tab"), { ...view, questions: [question] })
  expect(shown.remote?.questions).toEqual([question])
  const gone = applyView(shown, { ...view, questions: [] })
  expect(gone.remote?.questions).toEqual([])
})

it("replaces server-only queue rows when the next complete view removes them", () => {
  const first = applyView(conversation("tab"), view)
  const stopped = applyView(first, {
    ...view,
    messages: [],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  })
  expect(stopped.turns).toEqual([])
})

it("labels confirmed waiting work as queued without inventing an assistant message", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    pending: [
      { turnId: "run", text: "read", attachments: [], files: [], mode: "queued" },
    ],
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
  })
  expect(projected.turns).toHaveLength(1)
  expect(projected.turns[0]).toMatchObject({ from: "user", receipt: "queued" })
})

it("shows provider attachment as starting rather than model thinking", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    lifecycle: { phase: "starting" },
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
    pending: [
      { turnId: "run", text: "read", attachments: [], files: [], mode: "queued" },
    ],
  })
  expect(projected.phase).toBe("starting")
  expect(projected.remote?.lifecycle).toEqual({ phase: "starting" })
})

it("does not label queued work as model thinking after attachment failed", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    lifecycle: {
      phase: "failed",
      failure: { code: "provider", message: "Provider did not start" },
    },
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
    pending: [
      { turnId: "run", text: "read", attachments: [], files: [], mode: "queued" },
    ],
  })
  expect(projected.phase).toBe("idle")
  expect(projected.remote?.lifecycle.failure?.code).toBe("provider")
})

it("keeps selected work in the transcript while the first output is still pending", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    pending: [],
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
  })
  expect(projected.turns[0]).toMatchObject({ from: "user", receipt: "accepted" })
  expect(projected.remote?.pending).toEqual([])
})

function stoppedQueue(queueComplete: boolean) {
  const identities = ["one", "two", "three"]
  let tabs = emptyLocalTabs()
  for (const executionId of identities)
    tabs = beginSend(tabs, {
      conversationId: "c0",
      executionId,
      actionId: `${executionId}-action`,
      mode: "queued",
      content: textContent(executionId),
    })
  const queued = applyView(tabs.conversations[0]!, {
    ...view,
    messages: [],
    permissions: [],
    questions: [],
    tools: [],
    queueComplete: true,
    transcriptState: "complete",
    pending: identities.map((executionId) => ({
      turnId: executionId,
      text: executionId,
      attachments: [],
      files: [],
      mode: "queued" as const,
    })),
  })
  expect(userReceipts(queued.turns)).toEqual([
    ["one", "queued"],
    ["two", "queued"],
    ["three", "queued"],
  ])
  const stopped = applyView(queued, {
    ...view,
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
    queueComplete,
    messages: [
      {
        turnId: "three",
        userText: "three",
        attachments: [],
        files: [],
        parts: [],
        status: "cancelled",
      },
    ],
  })
  return { tabs: { ...tabs, conversations: [stopped] }, stopped }
}

function userReceipts(turns: Turn[]) {
  return turns
    .filter((turn): turn is UserTurn => turn.from === "user")
    .map((turn) => [turn.turnId, turn.receipt])
}

it("a complete empty queue retires confirmed queued rows the server no longer lists", () => {
  const { stopped } = stoppedQueue(true)
  expect(userReceipts(stopped.turns)).toEqual([["three", "delivered"]])
  expect(stopped.remote?.truncated).toBe(true)
  expect(stopped.remote?.queueComplete).toBe(true)
})

it("an accepted row the server stops listing is retired by a complete queue", () => {
  const sent = beginSend(emptyLocalTabs(), {
    conversationId: "c0",
    executionId: "run",
    actionId: "run-action",
    mode: "queued",
    content: textContent("read"),
  })
  const accepted = applyView(sent.conversations[0]!, {
    ...view,
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
  })
  expect(userReceipts(accepted.turns)).toEqual([["run", "accepted"]])

  const stopped = applyView(accepted, {
    ...view,
    messages: [],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  })
  expect(userReceipts(stopped.turns)).toEqual([])
})

it("an incomplete queue proves nothing and keeps confirmed queued rows", () => {
  const { stopped } = stoppedQueue(false)
  expect(userReceipts(stopped.turns)).toEqual([
    ["three", "delivered"],
    ["one", "queued"],
    ["two", "queued"],
  ])
})

it("a complete queue still keeps unacknowledged local sends and local failures", () => {
  const sent = beginSend(emptyLocalTabs(), {
    conversationId: "c0",
    executionId: "sending",
    actionId: "sending-action",
    mode: "queued",
    content: textContent("in flight"),
  })
  const uncertain = failSend(
    beginSend(sent, {
      conversationId: "c0",
      executionId: "uncertain",
      actionId: "uncertain-action",
      mode: "queued",
      content: textContent("uncertain"),
    }),
    "c0",
    "uncertain",
    "offline",
    { kind: "uncertain" },
  )
  const projected = applyView(uncertain.conversations[0]!, {
    ...view,
    messages: [],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
    queueComplete: true,
    transcriptState: "complete",
  })
  expect(userReceipts(projected.turns)).toEqual([
    ["sending", "sending"],
    ["uncertain", "unknown"],
  ])
})

const refused = { kind: "refused", reupload: false } as const

it("retires a refusal's reason with its sentence, and keeps both while the failed turn stands", () => {
  const sent = beginSend(emptyLocalTabs(), {
    conversationId: "c0",
    executionId: "run",
    actionId: "run-action",
    mode: "queued",
    content: textContent("read"),
  })
  const failed = failSend(
    sent,
    "c0",
    "run",
    "The agent was still starting and ran out of time.",
    refused,
    "agent-startup-deadline",
  ).conversations[0]!
  expect(failed.failure).toBe("agent-startup-deadline")
  const unrelated = applyView(failed, {
    ...view,
    messages: [],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  })
  expect(unrelated.error).toBe(failed.error)
  expect(unrelated.failure).toBe("agent-startup-deadline")
  const seen = applyView(failed, {
    ...view,
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
    messages: [{ ...view.messages[0]!, parts: [], status: "queued" }],
  })
  expect(seen.error).toBeUndefined()
  expect(seen.failure).toBeUndefined()
})

it("stale queued rows no longer hold the conversation in thinking after an offline rejection", () => {
  const { tabs } = stoppedQueue(true)
  const sending = beginSend(tabs, {
    conversationId: "c0",
    executionId: "next",
    actionId: "next-action",
    mode: "queued",
    content: textContent("next"),
  })
  const rejected = failSend(sending, "c0", "next", "Agent not configured", refused)
  expect(rejected.conversations[0]!.phase).toBe("idle")
  expect(rejected.conversations[0]!.draft).toEqual(textContent("next"))
})

const DIGEST = `sha256:${"ab".repeat(32)}`
it("shows a turn it never held the bytes for as text plus image references", () => {
  const picture = { digest: DIGEST, mediaType: "image/png" as const, size: 2048 }
  const applied = applyView(emptyLocalTabs().conversations[0]!, {
    ...view,
    tools: [],
    permissions: [],
    questions: [],
    messages: [
      {
        turnId: "captioned",
        userText: "what is this?",
        attachments: [picture],
        files: [],
        parts: [],
        status: "completed",
      },
      {
        turnId: "bare",
        userText: "",
        attachments: [picture, { ...picture, mediaType: "image/jpeg" }],
        files: [],
        parts: [],
        status: "queued",
      },
    ],
    pending: [
      {
        turnId: "bare",
        text: "",
        attachments: [picture, { ...picture, mediaType: "image/jpeg" }],
        files: [],
        mode: "queued",
      },
      {
        turnId: "waiting",
        text: "",
        attachments: [picture],
        files: [],
        mode: "queued",
      },
    ],
  })
  const users = applied.turns.filter((turn) => turn.from === "user")
  expect(users.map((turn) => turn.content)).toEqual([
    [
      { type: "text", text: "what is this?" },
      { type: "image-reference", ...picture },
    ],
    [
      { type: "image-reference", ...picture },
      { type: "image-reference", ...picture, mediaType: "image/jpeg" },
    ],
    [{ type: "image-reference", ...picture }],
  ])
  expect(applied.remote?.pending[1]?.attachments).toEqual([picture])
  expect(applied.remote?.capabilities.imageInput).toBe(false)
})

it("keeps a sent turn's local previews when the gateway echoes it by reference", () => {
  const file = {
    type: "file" as const,
    placementId: "f",
    upload: {
      status: "stored" as const,
      image: { digest: DIGEST, mediaType: "image/png" as const, size: 2048 },
    },
    resource: AttachmentResource.create({
      name: "finder.png",
      mimeType: "image/png",
      size: 2048,
      previewUrl: "blob:finder",
      path: null,
    }),
  }
  const base = emptyLocalTabs()
  const tabs = {
    ...base,
    conversations: [{ ...base.conversations[0]!, draft: [file] }],
  }
  const sent = beginSend(tabs, {
    conversationId: "c0",
    executionId: "mine",
    actionId: "action",
    mode: "queued",
    content: [file],
  })
  const applied = applyView(sent.conversations[0]!, {
    ...view,
    tools: [],
    permissions: [],
    questions: [],
    pending: [],
    messages: [
      {
        turnId: "mine",
        userText: "",
        attachments: [{ digest: DIGEST, mediaType: "image/png", size: 2048 }],
        files: [],
        parts: [],
        status: "running",
      },
    ],
  })
  expect(applied.turns[0]).toMatchObject({ from: "user", content: [file] })
})

it("names the tab as the gateway does, unless somebody renamed it", () => {
  const named = applyView(conversation("c0"), { ...view, title: "Flights to Lisbon" })
  expect(named.title).toBe("Flights to Lisbon")
  expect(applyView(named, { ...view, title: null }).title).toBe("Flights to Lisbon")
  const renamed = { ...conversation("c0"), title: "Trip", titleEdited: true as const }
  expect(applyView(renamed, { ...view, title: "Flights to Lisbon" }).title).toBe("Trip")
})

it("carries a usage limit without the provider failure sentence", () => {
  const result = applyView(conversation("tab"), {
    ...view,
    pending: [],
    usageLimitAutoContinue: true,
    messages: [
      {
        ...view.messages[0]!,
        status: "failed",
        parts: [],
        usageLimit: {
          provider: "claude",
          recovery: "timed_reset",
          resetsAtMs: 1_800_000_000_000,
          autoResuming: true,
        },
      },
    ],
  })
  const assistant = result.turns.find((turn) => turn.from === "assistant")
  expect(assistant).toMatchObject({
    from: "assistant",
    usageLimit: {
      provider: "claude",
      recovery: "timed_reset",
      resetsAtMs: 1_800_000_000_000,
      autoResuming: true,
    },
    status: "failed",
  })
  expect(assistant).not.toHaveProperty("error")
  expect(result.remote?.usageLimitAutoContinue).toBe(true)
})

it("carries authentication-required evidence separately from its diagnostic", () => {
  const result = applyView(conversation("tab"), {
    ...view,
    pending: [],
    messages: [
      {
        ...view.messages[0]!,
        status: "failed",
        error: "OAuth session expired",
        authenticationRequired: true,
      },
    ],
  })
  const assistant = result.turns.find((turn) => turn.from === "assistant")
  expect(assistant).toMatchObject({
    authenticationRequired: true,
    status: "OAuth session expired",
  })
  expect(assistant).not.toHaveProperty("requiredWorkFailed")
})

it("carries an independent required-work failure separately from the diagnostic", () => {
  const result = applyView(conversation("tab"), {
    ...view,
    pending: [],
    messages: [
      {
        ...view.messages[0]!,
        status: "failed",
        error: "The turn could not complete all required work.",
        authenticationRequired: true,
        requiredWorkFailed: true,
      },
    ],
  })
  expect(result.turns.find((turn) => turn.from === "assistant")).toMatchObject({
    authenticationRequired: true,
    requiredWorkFailed: true,
    status: "The turn could not complete all required work.",
  })
})

it("keeps the observed input boundary through pending acknowledgement and an incomplete replacement", () => {
  const base = emptyLocalTabs()
  const before = applyView(base.conversations[0]!, {
    ...view,
    messages: [{ ...view.messages[0]!, turnId: "B" }],
    pending: [],
  })
  const sent = beginSend(
    { ...base, conversations: [before] },
    {
      conversationId: "c0",
      executionId: "A",
      actionId: "action",
      mode: "queued",
      content: textContent("local"),
    },
  )
  const acknowledged = applyView(sent.conversations[0]!, {
    ...view,
    messages: [],
    pending: [{ turnId: "A", text: "local", attachments: [], files: [], mode: "queued" }],
  })
  expect(acknowledged.turns[0]).toMatchObject({
    turnId: "A",
    observedInput: "B",
    receipt: "queued",
  })
  const omitted = applyView(acknowledged, {
    ...view,
    queueComplete: false,
    messages: [],
    pending: [],
  })
  expect(omitted.turns[0]).toMatchObject({
    turnId: "A",
    observedInput: "B",
    receipt: "queued",
  })
})

it("carries the files its agent published as the view lists them, and replaces them with the next", () => {
  const published = {
    executionId: "run",
    name: "chart.png",
    digest: `sha256:${"a".repeat(64)}`,
    mediaType: "image/png",
    size: 3,
  }
  const first = applyView(conversation("tab"), { ...view, artifacts: [published] })
  expect(first.remote?.artifacts).toEqual([published])
  expect(applyView(first, { ...view, artifacts: [] }).remote?.artifacts).toEqual([])
})

it("carries the notes left in the conversation as the view lists them, and replaces them with the next", () => {
  const left = {
    id: "n1",
    text: "Mind the deploy window",
    author: { kind: "owner" as const, surface: "desktop" },
    deliveryState: "pending" as const,
    afterExecutionId: "run",
  }
  const first = applyView(conversation("tab"), { ...view, notes: [left] })
  expect(first.remote?.notes).toEqual([left])
  expect(first.turns).toEqual(applyView(conversation("tab"), view).turns)
  const taken = { ...left, deliveryState: "assigned" as const }
  expect(applyView(first, { ...view, notes: [taken] }).remote?.notes).toEqual([taken])
  expect(applyView(first, { ...view, notes: [] }).remote?.notes).toEqual([])
})

it("carries each record the view could not read, and replaces them with the next view", () => {
  const gap = { id: "12", afterExecutionId: "run" }
  const first = applyView(conversation("tab"), { ...view, unreadable: [gap] })
  expect(first.remote?.unreadable).toEqual([gap])
  expect(first.turns).toEqual(applyView(conversation("tab"), view).turns)
  expect(applyView(first, { ...view, unreadable: [] }).remote?.unreadable).toEqual([])
  expect(first.remote?.unreadableTruncated).toBe(false)
  expect(
    applyView(first, { ...view, unreadableTruncated: true }).remote?.unreadableTruncated,
  ).toBe(true)
})

it("preserves unchanged turn references when streaming updates only the latest turn", () => {
  const baseView: ConversationView = {
    ...view,
    pending: [],
    messages: [
      {
        turnId: "exec-1",
        userText: "First",
        attachments: [],
        files: [],
        parts: [{ offset: 0, kind: "text", text: "Done", toolId: "", noticeId: "" }],
        status: "completed",
      },
      {
        turnId: "exec-2",
        userText: "Second",
        attachments: [],
        files: [],
        parts: [{ offset: 0, kind: "text", text: "Part 1", toolId: "", noticeId: "" }],
        status: "running",
      },
    ],
  }
  const first = applyView(conversation("tab"), baseView)
  const second = applyView(first, {
    ...baseView,
    revision: "rev-2",
    messages: [
      {
        ...baseView.messages[0]!,
        parts: baseView.messages[0]!.parts.map((part) => ({ ...part })),
      },
      {
        ...baseView.messages[1]!,
        parts: [
          { offset: 0, kind: "text", text: "Part 1", toolId: "", noticeId: "" },
          { offset: 1, kind: "text", text: " Part 2", toolId: "", noticeId: "" },
        ],
      },
    ],
  })
  expect(second.turns[0]).toBe(first.turns[0])
  expect(second.turns[1]).toBe(first.turns[1])
  expect(second.turns[2]).toBe(first.turns[2])
  expect(second.turns[3]).not.toBe(first.turns[3])
  expect(second.turns[3]).toMatchObject({ from: "assistant", text: "Part 1 Part 2" })

  const metadataOnly = applyView(second, {
    ...baseView,
    revision: "rev-3",
    messages: [
      baseView.messages[0]!,
      {
        ...baseView.messages[1]!,
        parts: [
          { offset: 0, kind: "text", text: "Part 1", toolId: "", noticeId: "" },
          { offset: 1, kind: "text", text: " Part 2", toolId: "", noticeId: "" },
        ],
      },
    ],
    permissions: [],
  })
  expect(metadataOnly.turns).toBe(second.turns)
})

it("[TURN-019|test|panel-knows-what-to-send-again] keeps its words to send again when it was words alone", () => {
  const image = { digest: "sha256:a", mediaType: "image/png" as const, size: 4 }
  const left = {
    turnId: "left",
    userText: "Plot May",
    attachments: [],
    files: [],
    parts: [],
    status: "cancelled",
    notSent: true,
  }
  const drawn = (message: ConversationView["messages"][number]) =>
    applyView(conversation("c0"), { ...view, tools: [], messages: [message] }).turns.find(
      (turn): turn is UserTurn => turn.from === "user",
    )

  expect(drawn(left)?.notSent).toEqual({ words: "Plot May" })
  expect(drawn({ ...left, notSent: undefined })).not.toHaveProperty("notSent")
  for (const more of [
    { attachments: [image] },
    { files: [{ path: "/notes.md" }] },
    { plugin: "Weather" },
    { mcpApp: { server: "weather" } },
  ])
    expect(drawn({ ...left, ...more })?.notSent).toEqual({})
})

it("[MODEL-034|test|panel-reads-view-agent] keeps the chat's own agent and model without a runtime", () => {
  const projected = applyView(conversation("tab"), {
    ...view,
    agent: "codex",
    model: "no-longer-offered",
    runtime: undefined,
  })
  expect(projected.remote).toMatchObject({ agent: "codex", model: "no-longer-offered" })
})

const card = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open" as const,
  kind: "message" as const,
  message: { to: "Mia", text: "Running late." },
  actions: [{ id: "send", label: "Send", answer: "Send it." }],
  fallback: "A message to Mia is ready.",
}
const showing = (views: NonNullable<ConversationView["messages"][number]["views"]>) => ({
  ...view,
  messages: [{ ...view.messages[0], parts: [], views }],
})

it("keeps a turn that only shows a card, and redraws it when the card changes (CHATVIEW-007)", () => {
  const shown = applyView(conversation("tab"), showing([card]))
  const drawn = (tab: typeof shown) => tab.turns.find((turn) => turn.from === "assistant")
  expect(drawn(shown)).toMatchObject({ views: [card] })
  expect(applyView(shown, showing([{ ...card }])).turns).toBe(shown.turns)
  const answered = { ...card, state: "answered" as const, pressed: "send" }
  expect(drawn(applyView(shown, showing([answered])))).toMatchObject({
    views: [answered],
  })
})

it("takes back a refused press and leaves the draft alone (CHATVIEW-009)", () => {
  const press = { viewId: card.viewId, version: card.version, action: "send" }
  const pressed = (failure: "view-changed" | "conversation-capacity") => {
    const tabs = emptyLocalTabs()
    const id = tabs.activeId
    const sent = beginSend(tabs, {
      content: textContent("Send it."),
      conversationId: id,
      executionId: "press",
      actionId: "request",
      mode: "queued",
      besideDraft: true,
      press,
    })
    expect(sent.conversations[0].turns).toMatchObject([{ press }])
    return failSend(
      sent,
      id,
      "press",
      "No.",
      { kind: "refused", reupload: false },
      failure,
    ).conversations[0]
  }
  for (const failure of ["view-changed", "conversation-capacity"] as const)
    expect(pressed(failure)).toMatchObject({ turns: [], draft: [], error: "No." })
})
