import { readFileSync } from "node:fs"
import { describe, expect, it } from "vitest"

import {
  conversationDecisions,
  conversationId as readConversationId,
  conversationMutation as readConversationMutation,
  conversationReceipt as readConversationReceipt,
  conversationReorder as readConversationReorder,
  conversationView as readConversationView,
  decisionExplain,
  decisionForgetNote,
  decisionHelperQueue,
  decisionLog,
  decisionOverview,
  decisionSetHelper,
  decisionShowAnyway,
  decisionWordsKept,
  maxPolicyRevision,
  minExpectedPolicyRevision,
  minPolicyRevision,
  projectRules,
  ruleChange,
  ruleChanged,
  conversationPermission as readConversationPermission,
  conversationQuestion as readConversationQuestion,
  permissionReviewRange as readPermissionReviewRange,
} from "./conversation-validate.js"
import { checkedShape } from "./product-shape.js"
import type { ProductShapeName } from "../generated/product-shapes.js"

const CONVERSATION = "c0000000-0000-4000-8000-000000000000"

// Refused by the validator's own rule, or already by the schema at the boundary.
const refusedFor = (reason: string | RegExp) =>
  new RegExp(
    `${typeof reason === "string" ? reason.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") : reason.source}|^Invalid [A-Za-z]+ answer: `,
  )

// What the client does with an answer: the schema's check at the boundary,
// then the validator's own rules.
const shaped =
  <A extends unknown[], R>(
    shape: ProductShapeName,
    read: (value: unknown, ...rest: A) => R,
  ) =>
  (value: unknown, ...rest: A): R =>
    read(checkedShape(shape, value, shape), ...rest)
const conversationId = shaped("ConversationCreateResult", readConversationId)
const conversationMutation = shaped(
  "ConversationMutationResult",
  readConversationMutation,
)
const conversationReceipt = shaped("ConversationReceipt", readConversationReceipt)
const conversationReorder = shaped("ConversationReorderResult", readConversationReorder)
const conversationView = shaped("ConversationView", readConversationView)
const conversationPermission = shaped(
  "ConversationPermission",
  readConversationPermission,
)
const conversationQuestion = shaped("ConversationQuestion", readConversationQuestion)
const permissionReviewRange = shaped(
  "ConversationPermissionReviewResult",
  readPermissionReviewRange,
)
import { bounds } from "../generated/product.js"
import upgradeUrls from "../../../../protocol/product/samples/upgrade-urls.json"

const DIGEST = `sha256:${"0".repeat(64)}`
function entry(index = 0, origin = "harness", toolName = "write_file") {
  return { review: index.toString(16).padStart(32, "0"), origin, toolName }
}
function image(change: { size?: number } = {}) {
  return { digest: DIGEST, mimeType: "image/png", size: 3, ...change }
}

function messageParts(value: ReturnType<typeof view>) {
  return value.messages[1]!.parts as Array<{
    offset: number
    kind: string
    text: string
    toolId: string
    noticeId: string
    noticeKind?: "review" | "hook" | "deadline"
  }>
}

function view() {
  return {
    conversationId: CONVERSATION,
    title: null,
    revision: "1",
    serverNowMs: 1_700_000_000_000,
    approvalMode: "ask",
    model: "claude-sonnet-5",
    approvalModes: [
      {
        id: "ask",
        name: "Provider asks",
        description: "Uses the provider's native prompts.",
      },
    ],
    truncated: false,
    earlier: false,
    queueComplete: true,
    transcriptState: "complete",
    artifacts: [],
    artifactsTotal: 0,
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    messages: [
      {
        executionId: "queued",
        turn: 0,
        userText: "hello",
        attachments: [],
        files: [],
        status: "queued",
        parts: [],
      },
      {
        executionId: "running",
        turn: 0,
        userText: "run",
        attachments: [],
        files: [],
        status: "running",
        parts: [{ offset: 0, kind: "tool", text: "", toolId: "tool", noticeId: "" }],
      },
    ],
    pending: [
      {
        executionId: "queued",
        text: "hello",
        attachments: [],
        files: [],
        mode: "queued",
      },
    ],
    permissions: [],
    questions: [],
    tools: [
      {
        executionId: "running",
        toolId: "tool",
        title: "Tool",
        kind: "execute",
        status: "running",
        details: "",
        input: "{}",
        nativeHooks: "off",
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
}

describe("conversation view agreement", () => {
  it("reads a message that was never sent, and refuses one also owed a retry", () => {
    const base = view() as { messages: Record<string, unknown>[] }
    const read = (marks: Record<string, unknown>) =>
      conversationView(
        {
          ...base,
          messages: [{ ...base.messages[0], ...marks }, base.messages[1]],
        },
        CONVERSATION,
      )
    expect(read({ notSent: true }).messages[0]?.notSent).toBe(true)
    expect(() => read({ notSent: false })).toThrow()
    expect(() => read({ notSent: true, retryOwed: true })).toThrow(
      "Conversation notSent mark is invalid",
    )
  })

  it("keeps a message's retried mark, and refuses one that is not true", () => {
    const base = view() as { messages: Record<string, unknown>[] }
    const retried = { ...base.messages[0], retried: true }
    expect(
      conversationView({ ...base, messages: [retried, base.messages[1]] }, CONVERSATION)
        .messages[0].retried,
    ).toBe(true)
    expect(() =>
      conversationView(
        {
          ...base,
          messages: [{ ...base.messages[0], retried: false }, base.messages[1]],
        },
        CONVERSATION,
      ),
    ).toThrow(refusedFor("Conversation retried mark is not true"))
  })

  it("accepts a tool with no recorded hooks choice and refuses an unknown one", () => {
    const base = view() as { tools: Record<string, unknown>[] }
    const { nativeHooks: _, ...unmarked } = base.tools[0]
    expect(
      conversationView({ ...base, tools: [unmarked] }, CONVERSATION).tools[0].nativeHooks,
    ).toBeUndefined()
    expect(() =>
      conversationView(
        { ...base, tools: [{ ...base.tools[0], nativeHooks: "yes" }] },
        CONVERSATION,
      ),
    ).toThrow(refusedFor("Invalid native hooks choice"))
  })

  it("refuses two hooks choices for one execution", () => {
    const base = view() as {
      tools: Record<string, unknown>[]
      messages: { parts: Record<string, unknown>[] }[]
    }
    base.messages[1].parts.push({
      offset: 1,
      kind: "tool",
      text: "",
      toolId: "second",
      noticeId: "",
    })
    const second = { ...base.tools[0], toolId: "second" }
    expect(
      conversationView(
        { ...base, tools: [base.tools[0], { ...second, nativeHooks: "off" }] },
        CONVERSATION,
      ).tools,
    ).toHaveLength(2)
    expect(() =>
      conversationView(
        { ...base, tools: [base.tools[0], { ...second, nativeHooks: "on" }] },
        CONVERSATION,
      ),
    ).toThrow(refusedFor("An execution names two native hooks choices"))
  })

  it("requires a current transcript state and refuses unconfirmed controls", () => {
    const missing: Record<string, unknown> = view()
    delete missing.transcriptState
    expect(() => conversationView(missing, CONVERSATION)).toThrow()
    expect(() =>
      conversationView({ ...view(), transcriptState: "future" }, CONVERSATION),
    ).toThrow()
    for (const transcriptState of ["not_loaded", "partial", "stale", "unknown"]) {
      expect(() =>
        conversationView({ ...view(), transcriptState }, CONVERSATION),
      ).toThrow(refusedFor(/Unconfirmed/))
      const sample = view()
      const safe = {
        ...sample,
        transcriptState,
        queueComplete: false,
        pending: [],
        permissions: [],
        questions: [],
        capabilities: {
          ...sample.capabilities,
          queue: false,
          steer: false,
          permissions: false,
        },
      }
      expect(conversationView(safe, CONVERSATION).transcriptState).toBe(transcriptState)
    }
    expect(() =>
      conversationView({ ...view(), transcriptState: "complete_empty" }, CONVERSATION),
    ).toThrow(refusedFor(/Empty conversation/))
  })

  it("keeps each handoff a view lists, in the shape its kind has", () => {
    const sample = view()
    const switched = {
      handoffId: "h-switch",
      kind: "switch",
      atMs: 10,
      afterExecutionId: "run-1",
      from: { agent: "claude", model: "opus" },
      to: { agent: "codex", model: "gpt" },
    }
    const forked = {
      handoffId: "h-fork",
      kind: "fork",
      atMs: 5,
      turns: [
        {
          said: "Plan a trip",
          reply: "Lisbon",
          agent: {
            conversationId: "8b547a4b-6974-49a4-b878-d13a9c031f16",
            executionId: "source-turn",
          },
        },
        { said: "Sum it up", plugin: "notes" },
        {},
      ],
      omittedTurns: 3,
    }
    expect(
      conversationView({ ...sample, handoffs: [forked, switched] }, CONVERSATION)
        .handoffs,
    ).toEqual([forked, switched])
    // A switch from a provider this gateway has no agent for names only its model.
    expect(() =>
      conversationView(
        { ...sample, handoffs: [{ ...switched, from: { model: "old" } }] },
        CONVERSATION,
      ),
    ).not.toThrow()
    // The schema's floor: a count of none, though the gateway leaves it out.
    expect(() =>
      conversationView(
        { ...sample, handoffs: [{ ...forked, omittedTurns: 0 }] },
        CONVERSATION,
      ),
    ).not.toThrow()
    for (const wrong of [
      { ...switched, to: undefined },
      { ...switched, turns: [{ said: "x" }] },
      { ...forked, from: { model: "m" } },
      { ...forked, kind: "merge" },
      { ...forked, omittedTurns: -1 },
      { ...forked, omittedTurns: 1.5 },
      { ...forked, turns: [{ said: "" }] },
      { ...forked, turns: [{ said: "x", plugin: "Not An App" }] },
      { ...forked, turns: [{ ...forked.turns[0], plugin: "notes" }] },
      {
        ...forked,
        turns: [
          { said: "agent", agent: { conversationId: "not-a-uuid", executionId: "e" } },
        ],
      },
      {
        ...forked,
        turns: [
          {
            said: "agent",
            agent: { conversationId: "8b547a4b-6974-49a4-b878-d13a9c031f16" },
          },
        ],
      },
      { ...forked, extra: true },
    ])
      expect(() =>
        conversationView({ ...sample, handoffs: [wrong] }, CONVERSATION),
      ).toThrow()
    expect(() =>
      conversationView({ ...sample, handoffs: [forked, forked] }, CONVERSATION),
    ).toThrow(refusedFor(/Repeated conversation handoff id/))
    expect(() =>
      conversationView({ ...sample, handoffs: undefined }, CONVERSATION),
    ).toThrow(refusedFor(/handoffs/))
  })

  it("keeps a line for a record it could not read, including when the chat is otherwise empty", () => {
    const sample = view()
    const empty = {
      ...sample,
      messages: [],
      pending: [],
      tools: [],
      transcriptState: "complete_empty",
      unreadable: [{ id: "4" }, { id: "12", afterExecutionId: "run-1" }],
    }
    expect(conversationView(empty, CONVERSATION).unreadable).toEqual([
      { id: "4" },
      { id: "12", afterExecutionId: "run-1" },
    ])
    expect(conversationView(empty, CONVERSATION).unreadableTruncated).toBe(false)
    expect(
      conversationView({ ...empty, unreadableTruncated: true }, CONVERSATION)
        .unreadableTruncated,
    ).toBe(true)
    expect(() =>
      conversationView({ ...empty, unreadableTruncated: "yes" }, CONVERSATION),
    ).toThrow(refusedFor(/unreadableTruncated/))
    expect(() =>
      conversationView({ ...empty, unreadable: [{ id: "01" }] }, CONVERSATION),
    ).toThrow(refusedFor(/unreadable id/))
    expect(() =>
      conversationView(
        { ...empty, unreadable: [{ id: "4" }, { id: "4" }] },
        CONVERSATION,
      ),
    ).toThrow(refusedFor(/Repeated conversation unreadable id/))
    expect(() =>
      conversationView(
        { ...empty, unreadable: [{ id: "4", report: true }] },
        CONVERSATION,
      ),
    ).toThrow(refusedFor(/unknown fields/))
    const tooMany = Array.from({ length: 33 }, (_, index) => ({ id: String(index) }))
    expect(() =>
      conversationView({ ...empty, unreadable: tooMany }, CONVERSATION),
    ).toThrow(refusedFor(/unreadable/))
  })

  it("lists the product fixture's question by its entry", () => {
    const fixtures = JSON.parse(
      readFileSync(
        new URL("../../../../protocol/product/fixtures.json", import.meta.url),
        "utf8",
      ),
    )
    const sample = fixtures.ConversationView
    const parsed = conversationView(sample, sample.conversationId)
    expect(parsed.questions[0]?.question).toMatch(/^[0-9a-f]{32}$/)
    expect(parsed.capabilities.agentFeatures.incomingElicitation).toBe(
      "supported_with_correlated_round_trip",
    )
  })

  it("retains a background task association and rejects malformed identities", () => {
    const value = view()
    Object.assign(value.tools[0]!, { backgroundTaskId: "background-1" })
    expect(conversationView(value, CONVERSATION).tools[0]?.backgroundTaskId).toBe(
      "background-1",
    )
    for (const invalid of [
      "",
      "contains space",
      "a".repeat(bounds.maxBackgroundTaskIdBytes + 1),
      null,
    ]) {
      Object.assign(value.tools[0]!, { backgroundTaskId: invalid })
      expect(() => conversationView(value, CONVERSATION)).toThrow()
    }
  })

  it("accepts complete matching pending and tool evidence", () => {
    expect(conversationView(view(), CONVERSATION).revision).toBe("1")
  })

  it("accepts a tool's MCP identity and structured result within the published bounds", () => {
    const atBound = `{"a":"${"x".repeat(bounds.maxMcpArgumentsBytes - 8)}"}`
    const value = view()
    Object.assign(value.tools[0]!, {
      mcp: {
        server: "é".repeat(bounds.maxMcpNameBytes / 2),
        tool: "show",
        resourceUri: `ui://${"é".repeat((bounds.maxUiResourceUriBytes - 6) / 2)}`,
        argumentsJson: atBound,
      },
      structuredContent: "a".repeat(bounds.maxToolStructuredContentBytes),
    })
    expect(conversationView(value, CONVERSATION).tools[0]).toMatchObject({
      mcp: { tool: "show", argumentsJson: atBound },
    })
    // Without them the tool reads as it always has.
    expect(conversationView(view(), CONVERSATION).tools[0]?.mcp).toBeUndefined()
  })

  it("accepts a tool's start and end times, and a tool without them", () => {
    const value = view()
    Object.assign(value.tools[0]!, {
      startedAtMs: 1_700_000_000_000,
      endedAtMs: 1_700_000_000_420,
    })
    expect(conversationView(value, CONVERSATION).tools[0]).toMatchObject({
      startedAtMs: 1_700_000_000_000,
      endedAtMs: 1_700_000_000_420,
    })
    expect(conversationView(view(), CONVERSATION).tools[0]?.startedAtMs).toBeUndefined()
    for (const mutation of [
      { startedAtMs: -1 },
      { endedAtMs: 1.5 },
      { startedAtMs: "1" },
    ]) {
      const value = view()
      Object.assign(value.tools[0]!, mutation)
      expect(
        () => conversationView(value, CONVERSATION),
        JSON.stringify(mutation),
      ).toThrow()
    }
  })

  it("accepts the files a tool changed within their bounds, and nothing past them", () => {
    const value = view()
    const changes = [
      { path: "new.ts", after: "export {}", cut: false },
      { path: "big.ts", before: "a", after: "b", cut: true },
    ]
    Object.assign(value.tools[0]!, { changes })
    expect(conversationView(value, CONVERSATION).tools[0]?.changes).toEqual(changes)
    Object.assign(value.tools[0]!, { changesCut: true })
    expect(conversationView(value, CONVERSATION).tools[0]?.changesCut).toBe(true)
    for (const changesCut of ["yes", 1]) {
      const value = view()
      Object.assign(value.tools[0]!, { changes, changesCut })
      expect(() => conversationView(value, CONVERSATION)).toThrow()
    }
    for (const changes of [
      [{ path: "", after: "", cut: false }],
      [{ path: "a", after: "x".repeat(7001), cut: false }],
      [{ path: "a", before: "x".repeat(7001), after: "", cut: false }],
      [{ path: "a", after: "", cut: "no" }],
      [{ path: "a", after: "", cut: false, extra: 1 }],
      Array.from({ length: 17 }, () => ({ path: "a", after: "", cut: false })),
    ]) {
      const value = view()
      Object.assign(value.tools[0]!, { changes })
      expect(
        () => conversationView(value, CONVERSATION),
        JSON.stringify(changes).slice(0, 80),
      ).toThrow()
    }
  })

  it("accepts subagent tool steps within their bounds and rejects invalid shapes", () => {
    const value = view()
    const steps = [
      {
        toolId: "sub-1",
        title: "Read src/main.rs",
        kind: "read",
        status: "completed",
        startedAtMs: 1_000,
        endedAtMs: 1_200,
      },
      {
        toolId: "sub-2",
        title: "Search",
        kind: "",
        status: "running",
      },
    ]
    Object.assign(value.tools[0]!, { steps })
    expect(conversationView(value, CONVERSATION).tools[0]?.steps).toEqual(steps)
    Object.assign(value.tools[0]!, { stepsCut: true })
    expect(conversationView(value, CONVERSATION).tools[0]?.stepsCut).toBe(true)
    for (const stepsCut of ["yes", 1]) {
      const value = view()
      Object.assign(value.tools[0]!, { steps, stepsCut })
      expect(() => conversationView(value, CONVERSATION)).toThrow()
    }
    for (const bad of [
      [{ toolId: "", title: "x", kind: "read", status: "running" }],
      [{ toolId: "sub-1", title: "x", kind: "unknown", status: "running" }],
      [{ toolId: "sub-1", title: "x", kind: "read", status: "running", extra: 1 }],
      [
        { toolId: "dup", title: "a", kind: "read", status: "running" },
        { toolId: "dup", title: "b", kind: "read", status: "completed" },
      ],
      Array.from({ length: 33 }, (_, i) => ({
        toolId: `sub-${i}`,
        title: "Read",
        kind: "read",
        status: "completed",
      })),
    ]) {
      const value = view()
      Object.assign(value.tools[0]!, { steps: bad })
      expect(
        () => conversationView(value, CONVERSATION),
        JSON.stringify(bad).slice(0, 80),
      ).toThrow()
    }
  })

  it("rejects a tool's MCP identity or structured result outside the published bounds", () => {
    const mutations: Array<Record<string, unknown>> = [
      { mcp: { server: "", tool: "show" } },
      { mcp: { server: "charts", tool: "" } },
      { mcp: { server: "a".repeat(bounds.maxMcpNameBytes + 1), tool: "show" } },
      { mcp: { server: "charts", tool: "é".repeat(bounds.maxMcpNameBytes / 2 + 1) } },
      { mcp: { server: "charts" } },
      { mcp: { server: "charts", tool: "show", resourceUri: "" } },
      {
        mcp: {
          server: "charts",
          tool: "show",
          resourceUri: `ui://${"a".repeat(bounds.maxUiResourceUriBytes - 4)}`,
        },
      },
      { mcp: { server: "charts", tool: "show", other: "x" } },
      { mcp: "charts" },
      { structuredContent: "a".repeat(bounds.maxToolStructuredContentBytes + 1) },
      { structuredContent: { rows: 2 } },
      {
        mcp: {
          server: "charts",
          tool: "show",
          argumentsJson: `{"a":"${"x".repeat(bounds.maxMcpArgumentsBytes - 7)}"}`,
        },
      },
    ]
    for (const mutation of mutations) {
      const value = view()
      Object.assign(value.tools[0]!, mutation)
      expect(
        () => conversationView(value, CONVERSATION),
        JSON.stringify(mutation),
      ).toThrow()
    }
  })

  it("keeps the committed approval mode separate from a pending request", () => {
    const value = {
      ...view(),
      approvalModes: [
        { id: "ask", name: "Provider asks", description: "Native prompts." },
        { id: "auto", name: "Automatic review", description: "Provider review." },
      ],
      approvalModeChange: {
        requestId: "mode-auto",
        requestedMode: "auto",
        status: "recovery_required",
      },
    }
    const parsed = conversationView(value, CONVERSATION)
    expect(parsed.approvalMode).toBe("ask")
    expect(parsed.approvalModeChange?.requestedMode).toBe("auto")
    value.approvalModeChange.status = "complete"
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("Invalid conversation state"),
    )
  })

  it("accepts one bounded local notice and rejects a repeated identity", () => {
    const value = view()
    messageParts(value).push({
      offset: 1,
      kind: "local_notice",
      text: "Nessa declined.",
      toolId: "",
      noticeId: "1",
      noticeKind: "review",
    })
    expect(conversationView(value, CONVERSATION).messages[1]!.parts[1]!.noticeId).toBe(
      "1",
    )
    messageParts(value).push({
      offset: 2,
      kind: "local_notice",
      text: "conflicting duplicate",
      toolId: "",
      noticeId: "1",
      noticeKind: "review",
    })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("repeats a local notice identity"),
    )
  })

  it("accepts a tool call as one part and rejects a second part for it", () => {
    const value = view()
    expect(conversationView(value, CONVERSATION).messages[1]!.parts).toHaveLength(1)
    value.messages[1]!.parts.push({
      offset: 1,
      kind: "tool",
      text: "",
      toolId: "tool",
      noticeId: "",
    })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("repeats a tool call part"),
    )
  })

  it("keeps a hook notice beside a review notice that uses the same decimal", () => {
    const value = view()
    const parts = messageParts(value)
    parts.push(
      {
        offset: 1,
        kind: "local_notice",
        text: "Nessa declined.",
        toolId: "",
        noticeId: "7",
        noticeKind: "review",
      },
      {
        offset: 2,
        kind: "local_notice",
        text: "Nessa stopped this turn.",
        toolId: "",
        noticeId: "7",
        noticeKind: "hook",
      },
    )
    expect(
      conversationView(value, CONVERSATION).messages[1]!.parts.map(
        (part) => part.noticeKind,
      ),
    ).toEqual([undefined, "review", "hook"])
    parts.push({
      offset: 3,
      kind: "local_notice",
      text: "Denied automatically.",
      toolId: "",
      noticeId: "7",
      noticeKind: "deadline",
    })
    expect(
      conversationView(value, CONVERSATION).messages[1]!.parts.map(
        (part) => part.noticeKind,
      ),
    ).toEqual([undefined, "review", "hook", "deadline"])
    parts.push({
      offset: 4,
      kind: "local_notice",
      text: "another deadline",
      toolId: "",
      noticeId: "7",
      noticeKind: "deadline",
    })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("repeats a local notice identity"),
    )
    parts.pop()
    parts.push({
      offset: 4,
      kind: "local_notice",
      text: "another hook",
      toolId: "",
      noticeId: "7",
      noticeKind: "hook",
    })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("repeats a local notice identity"),
    )
    parts.pop()
    delete parts[1]!.noticeKind
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("local notice has no source"),
    )
    parts[1]!.noticeKind = "review"
    parts[0]!.noticeKind = "review"
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("non-notice part has a notice identity"),
    )
  })

  it("rejects a local notice identity outside the SDK sequence range", () => {
    const value = view()
    messageParts(value).push({
      offset: 1,
      kind: "local_notice",
      text: "Nessa declined.",
      toolId: "",
      noticeId: "18446744073709551616",
      noticeKind: "review",
    })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("local notice has no valid identity"),
    )
  })

  it("rejects contradictory pending text when queue evidence is complete", () => {
    const value = view()
    value.pending[0]!.text = "different"
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("Pending execution contradicts"),
    )
  })

  it("accepts matching pending and message text above the former preview limit", () => {
    const value = view()
    const text = "😀".repeat(2048)
    value.messages[0]!.userText = text
    value.pending[0]!.text = text

    expect(new TextEncoder().encode(text)).toHaveLength(8192)
    expect(() => conversationView(value, CONVERSATION)).not.toThrow()
  })

  it("K10: reads who wrote a turn, and holds the waiting input to the same author", () => {
    const written = {
      executionId: "running",
      toolId: "tool",
      server: "charts",
      tool: "show",
    }
    const value = view() as ReturnType<typeof view> & {
      messages: Record<string, unknown>[]
      pending: Record<string, unknown>[]
    }
    value.messages[0]!.app = written
    value.pending[0]!.app = written
    expect(conversationView(value, CONVERSATION).messages[0]!.app).toEqual(written)

    // One submission seen twice: an app's turn waiting as the person's is
    // as contradictory as different text.
    const person = structuredClone(value)
    delete person.pending[0]!.app
    expect(() => conversationView(person, CONVERSATION)).toThrow(
      refusedFor("Pending execution contradicts"),
    )
    const other = structuredClone(value)
    other.pending[0]!.app = { ...written, toolId: "other" }
    expect(() => conversationView(other, CONVERSATION)).toThrow(
      refusedFor("Pending execution contradicts"),
    )
    for (const app of [
      { ...written, extra: 1 },
      { ...written, executionId: "" },
      { ...written, toolId: "x".repeat(257) },
      { ...written, server: "x".repeat(bounds.maxMcpNameBytes + 1) },
      { ...written, tool: "" },
      "charts",
      null,
    ]) {
      const invalid = structuredClone(value)
      invalid.messages[0]!.app = app
      expect(() => conversationView(invalid, CONVERSATION), JSON.stringify(app)).toThrow()
    }
  })

  it("correlates an agent's waiting input with its saved turn and note origin", () => {
    const origin = {
      conversationId: "00000000-0000-4000-8000-000000000001",
      executionId: "source-turn",
    }
    const value = view() as Omit<
      ReturnType<typeof view>,
      "messages" | "pending" | "notes"
    > & {
      messages: Record<string, unknown>[]
      pending: Record<string, unknown>[]
      notes: Record<string, unknown>[]
    }
    value.messages[0]!.agent = origin
    value.pending[0]!.agent = origin
    value.notes.push({
      messageId: "note-1",
      text: "agent note",
      acceptedAtMs: 1,
      delivery: "record_only",
      deliveryState: "recorded",
      author: { kind: "agent", surface: "panel", agent: origin },
    })
    expect(conversationView(value, CONVERSATION).messages[0]!.agent).toEqual(origin)
    for (const change of [
      (copy: typeof value) => {
        copy.pending[0]!.agent = { ...origin, executionId: "other" }
      },
      (copy: typeof value) => {
        delete copy.pending[0]!.agent
      },
      (copy: typeof value) => {
        copy.messages[0]!.app = {
          executionId: "running",
          toolId: "tool",
          server: "s",
          tool: "t",
        }
      },
      (copy: typeof value) => {
        copy.notes[0]!.author = { kind: "owner", surface: "panel", agent: origin }
      },
      (copy: typeof value) => {
        copy.notes[0]!.author = { kind: "agent", surface: "panel" }
      },
    ]) {
      const copy = structuredClone(value)
      change(copy)
      expect(() => conversationView(copy, CONVERSATION)).toThrow()
    }
  })

  it("allows pending text mismatch when bounded evidence is truncated", () => {
    const value = view()
    value.truncated = true
    value.pending[0]!.text = "bounded preview"
    expect(() => conversationView(value, CONVERSATION)).not.toThrow()
  })

  it("rejects orphan and cross-execution tool state in complete views", () => {
    const orphan = view()
    orphan.messages[1]!.parts = []
    expect(() => conversationView(orphan, CONVERSATION)).toThrow(refusedFor("orphaned"))

    const mismatch = view()
    mismatch.tools[0]!.executionId = "queued"
    expect(() => conversationView(mismatch, CONVERSATION)).toThrow()
  })

  it("allows bounded tool omissions only when the view says it is truncated", () => {
    const value = view()
    value.truncated = true
    value.tools = []
    expect(() => conversationView(value, CONVERSATION)).not.toThrow()
  })

  it("reads who asked for a review: the agent, or an app naming the tool it asked for", () => {
    const withOrigin = (origin: unknown) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Review",
        toolName: "delete_rows",
        argumentsJson: "{}",
        origin,
        ask: "tool",
        options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
      }
    }
    for (const origin of [
      { kind: "harness" },
      { kind: "app", server: "charts", tool: "delete_rows" },
    ])
      expect(() => conversationPermission(withOrigin(origin))).not.toThrow()
    for (const origin of [
      undefined,
      {},
      { kind: "plugin" },
      { kind: "app" },
      { kind: "app", server: "charts" },
      { kind: "app", tool: "delete_rows" },
      { kind: "app", server: "", tool: "delete_rows" },
      { kind: "app", server: "charts", tool: "" },
      { kind: "harness", tool: "delete_rows" },
      { kind: "app", server: "charts", tool: "delete_rows", extra: true },
    ])
      expect(() => conversationPermission(withOrigin(origin))).toThrow()
  })

  it("reads a review's whole input, whatever its size, as the agent gave it", () => {
    const withInput = (argumentsJson: string) => ({
      review: "0".repeat(32),
      executionId: "running",
      permissionId: "permission",
      toolId: "tool",
      title: "Write",
      toolName: "Write",
      argumentsJson,
      origin: { kind: "harness" },
      ask: "tool",
      options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
    })
    // Not JSON, and need not be; and a 100 KB Write is read whole.
    for (const input of [
      '{"content":"é',
      JSON.stringify({ content: "x".repeat(100_000) }),
    ])
      expect(conversationPermission(withInput(input)).argumentsJson).toBe(input)
    // A review says only what it shows: no account of a part left out.
    expect(() =>
      conversationPermission({ ...withInput("{}"), argumentsComplete: true }),
    ).toThrow(refusedFor("unknown fields"))
    expect(() =>
      conversationPermission({ ...withInput("{}"), argumentsBytes: 2 }),
    ).toThrow(refusedFor("unknown fields"))
  })

  it("lists each waiting question by a small entry under its key, and reads it whole apart", () => {
    const listing = (questions: unknown[]) => {
      const value: Record<string, unknown> = view()
      value.questions = questions
      return () => conversationView(value, CONVERSATION)
    }
    const entry = (index: number) => ({
      question: index.toString(16).padStart(32, "0"),
      message: "é".repeat(bounds.maxQuestionEntryMessageBytes / 2),
    })
    const most = Array.from({ length: bounds.maxOpenQuestions }, (_, index) =>
      entry(index),
    )
    expect(listing(most)()).toMatchObject({ questions: most })
    expect(listing([...most, entry(most.length)])).toThrow()
    expect(listing([entry(1), entry(1)])).toThrow(refusedFor("repeats a question"))
    expect(listing([{ ...entry(1), question: "Q".repeat(32) }])).toThrow(
      refusedFor("question key"),
    )
    expect(listing([{ ...entry(1), message: "x".repeat(49) }])).toThrow()
    expect(listing([{ ...entry(1), executionId: "running" }])).toThrow(
      refusedFor("unknown fields"),
    )
    const asked = {
      question: "0".repeat(32),
      executionId: "running",
      questionId: "ask",
      message: "Which?",
      questions: [
        {
          key: "environment",
          prompt: "Where?",
          header: null,
          multiSelect: false,
          freeText: false,
          required: true,
          options: [{ value: "staging", label: "Staging", description: null }],
        },
      ],
    }
    expect(conversationQuestion(asked)).toEqual(asked)
    expect(() => conversationQuestion({ ...asked, question: "ask" })).toThrow(
      refusedFor("question key"),
    )
    expect(() => conversationQuestion({ ...asked, questions: [] })).toThrow(
      refusedFor("asks nothing"),
    )
    const { question: _key, ...unkeyed } = asked
    expect(() => conversationQuestion(unkeyed)).toThrow()
  })

  it("refuses a review shown without the key it is listed under", () => {
    const shown = {
      review: "0".repeat(32),
      executionId: "running",
      permissionId: "permission",
      toolId: "tool",
      title: "Write",
      toolName: "Write",
      argumentsJson: "{}",
      origin: { kind: "harness" },
      ask: "tool",
      options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
    }
    expect(conversationPermission(shown).review).toBe(shown.review)
    const { review: _key, ...unkeyed } = shown
    expect(() => conversationPermission(unkeyed)).toThrow()
    expect(() => conversationPermission({ ...shown, review: "permission" })).toThrow(
      refusedFor("review key"),
    )
  })

  it("reads one range of a review, held to the range asked", () => {
    const data = (text: string) => btoa(text)
    expect(
      permissionReviewRange({ offset: 0, totalBytes: 5, data: data("hello") }, 0, 8),
    ).toMatchObject({ totalBytes: 5, bytes: new TextEncoder().encode("hello") })
    expect(
      permissionReviewRange({ offset: 2, totalBytes: 5, data: data("ll") }, 2, 2, 5)
        .bytes,
    ).toEqual(new TextEncoder().encode("ll"))
    for (const [value, offset, maxBytes, totalBytes] of [
      // Another range, a short or long one, a length that moved.
      [{ offset: 1, totalBytes: 5, data: data("hello") }, 0, 8, undefined],
      [{ offset: 0, totalBytes: 5, data: data("hell") }, 0, 8, undefined],
      [{ offset: 0, totalBytes: 5, data: data("hello!") }, 0, 8, undefined],
      [{ offset: 0, totalBytes: 6, data: data("hello") }, 0, 8, 5],
      [{ offset: 5, totalBytes: 5, data: "" }, 5, 8, undefined],
      // A review is never empty, nor longer than the most one can be.
      [{ offset: 0, totalBytes: 0, data: "" }, 0, 8, undefined],
      [{ offset: 0, totalBytes: bounds.maxReviewBytes + 1, data: "" }, 0, 8, undefined],
      [{ offset: 0, totalBytes: -1, data: "" }, 0, 8, undefined],
      [{ offset: 0, totalBytes: 5, data: data("hello"), extra: 1 }, 0, 8, undefined],
    ] as const)
      expect(() => permissionReviewRange(value, offset, maxBytes, totalBytes)).toThrow()
  })

  it("reads a review's deadline and refuses one it cannot show", () => {
    const withDeadline = (deadline: unknown) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Review",
        toolName: "Write",
        argumentsJson: "{}",
        origin: { kind: "harness" },
        ask: "tool",
        options: [{ id: "deny", label: "Deny", effect: "deny", remembers: false }],
        deadline,
      }
    }
    const reason =
      "No human answered in time. Continue without this tool or try another approach."
    const deadline = {
      waitMs: 30_000,
      dueAtMs: 1_700_000_030_000,
      effect: "deny" as const,
      reason,
      stopsTurn: false,
    }
    const read = conversationPermission(withDeadline(deadline))
    expect(read.deadline).toEqual(deadline)
    expect(
      conversationPermission(withDeadline({ ...deadline, stopsTurn: true })).deadline
        ?.stopsTurn,
    ).toBe(true)
    const allowed = { ...deadline, effect: "allow" as const, stopsTurn: false }
    expect(conversationPermission(withDeadline(allowed)).deadline).toEqual(allowed)
    for (const broken of [
      { waitMs: 0, dueAtMs: deadline.dueAtMs, effect: "deny", reason, stopsTurn: false },
      {
        waitMs: 86_400_001,
        dueAtMs: deadline.dueAtMs,
        effect: "deny",
        reason,
        stopsTurn: false,
      },
      { waitMs: 30_000, dueAtMs: 0, effect: "deny", reason, stopsTurn: false },
      { waitMs: 30_000, dueAtMs: 1.5, effect: "deny", reason, stopsTurn: false },
      {
        waitMs: 30_000,
        dueAtMs: deadline.dueAtMs,
        effect: "later",
        reason,
        stopsTurn: false,
      },
      {
        waitMs: 30_000,
        dueAtMs: deadline.dueAtMs,
        effect: "deny",
        reason: " ",
        stopsTurn: false,
      },
      {
        waitMs: 30_000,
        dueAtMs: deadline.dueAtMs,
        effect: "deny",
        reason: "line\nbreak",
        stopsTurn: false,
      },
      { waitMs: 30_000, dueAtMs: deadline.dueAtMs, effect: "deny", stopsTurn: false },
      { waitMs: 30_000, effect: "deny", reason, stopsTurn: false },
      {
        waitMs: 30_000,
        dueAtMs: deadline.dueAtMs,
        effect: "deny",
        reason,
        stopsTurn: "no",
      },
      { ...deadline, effect: "allow", stopsTurn: true },
      { ...deadline, later: true },
    ])
      expect(() => conversationPermission(withDeadline(broken))).toThrow()
  })

  it("reads the gateway's time the view was sent at, and refuses a view without a usable one", () => {
    expect(conversationView(view(), CONVERSATION).serverNowMs).toBe(1_700_000_000_000)
    for (const broken of [undefined, 0, -1, 1.5, "1700000000000", 2 ** 53]) {
      const value: Record<string, unknown> = view()
      if (broken === undefined) delete value.serverNowMs
      else value.serverNowMs = broken
      expect(() => conversationView(value, CONVERSATION), String(broken)).toThrow(
        refusedFor("Invalid conversation serverNowMs"),
      )
    }
  })

  it("refuses an app's review that names a tool other than the one it reviews", () => {
    const withTools = (tool: string, toolName: string) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Review",
        toolName,
        argumentsJson: "{}",
        origin: { kind: "app", server: "charts", tool },
        ask: "tool",
        options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
      }
    }
    expect(() =>
      conversationPermission(withTools("app_delete_rows", "app_delete_rows")),
    ).not.toThrow()
    for (const [tool, toolName] of [
      ["app_delete_row", "app_delete_rows"],
      ["App_Delete_Rows", "app_delete_rows"],
    ])
      expect(() => conversationPermission(withTools(tool, toolName))).toThrow(
        refusedFor("An app's review names a tool other than the one it reviews"),
      )
  })

  it("D19 (#390): reads what a review asks as a closed set, and refuses a view whose review asks nothing it knows", () => {
    const withAsk = (ask: unknown, keep = true) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "The show app on charts asks to send a message as you",
        toolName: "show",
        argumentsJson: '{"text":"Plot May"}',
        origin: { kind: "app", server: "charts", tool: "show" },
        ...(keep ? { ask } : {}),
        options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
      }
    }
    for (const ask of ["tool", "message"])
      expect(conversationPermission(withAsk(ask)).ask).toBe(ask)
    expect(() => conversationPermission(withAsk(undefined, false))).toThrow()
    for (const ask of [null, "", "Message", "send_message", "tool ", 1, {}])
      expect(() => conversationPermission(withAsk(ask))).toThrow()
  })

  it("D19 (#390): refuses a review the agent asked for that asks to send a message, a contradiction", () => {
    const withOrigin = (ask: string) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Run write_file",
        toolName: "write_file",
        argumentsJson: "{}",
        origin: { kind: "harness" },
        ask,
        options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
      }
    }
    expect(conversationPermission(withOrigin("tool")).ask).toBe("tool")
    expect(() => conversationPermission(withOrigin("message"))).toThrow(
      refusedFor("A review the agent asked for asks to send a message"),
    )
  })

  it("reads what each permission option decides, and refuses an option that does not say", () => {
    const withOptions = (options: unknown[]) => {
      return {
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Review",
        toolName: "write_file",
        argumentsJson: "{}",
        origin: { kind: "harness" },
        ask: "tool",
        options,
      }
    }
    const read = conversationPermission(
      withOptions([
        { id: "a", label: "Allow", effect: "allow", remembers: false },
        { id: "d", label: "Deny", effect: "deny", remembers: false },
      ]),
    )
    expect(read.options.map((option) => option.effect)).toEqual(["allow", "deny"])
    for (const option of [
      { id: "a", label: "Allow" },
      { id: "a", label: "Allow", effect: "always" },
      { id: "a", label: "Allow", effect: "" },
      { id: "a", label: "Allow", effect: true },
      { id: "a", label: "Allow", effect: "allow" },
      { id: "a", label: "Allow", effect: "allow", remembers: "yes" },
    ])
      expect(() => conversationPermission(withOptions([option]))).toThrow()
  })

  it("rejects unknown fields at the view and nested schema boundaries", () => {
    const mutations: Array<(value: ReturnType<typeof view>) => void> = [
      (value) => Object.assign(value, { extra: true }),
      (value) => Object.assign(value.messages[0]!, { extra: true }),
      (value) => Object.assign(value.messages[1]!.parts[0]!, { extra: true }),
      (value) => Object.assign(value.pending[0]!, { extra: true }),
      (value) => Object.assign(value.tools[0]!, { extra: true }),
      (value) => Object.assign(value.capabilities, { extra: true }),
    ]
    for (const mutate of mutations) {
      const value = view()
      mutate(value)
      expect(() => conversationView(value, CONVERSATION)).toThrow(
        refusedFor("unknown fields"),
      )
    }

    const permission = view()
    Object.assign(permission, {
      permissions: [{ ...entry(), extra: true }],
    })
    expect(() => conversationView(permission, CONVERSATION)).toThrow(
      refusedFor("unknown fields"),
    )
    expect(() =>
      conversationPermission({
        review: "0".repeat(32),
        executionId: "running",
        permissionId: "permission",
        toolId: "tool",
        title: "Review",
        toolName: "write_file",
        argumentsJson: "{}",
        origin: { kind: "harness" },
        ask: "tool",
        options: [{ id: "allow", label: "Allow", effect: "allow", extra: true }],
      }),
    ).toThrow(refusedFor("unknown fields"))
  })

  it("lists each waiting review by its key alone, whatever is confirmed of the transcript", () => {
    const listing = (permissions: unknown[], transcriptState = "complete") => {
      const value: Record<string, unknown> = view()
      value.permissions = permissions
      if (transcriptState !== "complete") {
        value.transcriptState = transcriptState
        value.queueComplete = false
        value.pending = []
        const capabilities = value.capabilities as Record<string, unknown>
        capabilities.queue = false
        capabilities.steer = false
        capabilities.permissions = false
      }
      return value
    }
    // The most a view lists, each at its largest, in any transcript state.
    const most = Array.from({ length: bounds.maxListedReviews }, (_, index) =>
      entry(index, index % 9 === 0 ? "app" : "harness", "\u{1F600}".repeat(16)),
    )
    expect(conversationView(listing(most), CONVERSATION).permissions).toEqual(most)
    expect(() =>
      conversationView(listing([entry()], "partial"), CONVERSATION),
    ).not.toThrow()
    for (const broken of [
      [...most, entry(bounds.maxListedReviews)],
      [entry(1), entry(1)],
      [{ ...entry(), review: "0123456789ABCDEF0123456789ABCDEF" }],
      [{ ...entry(), review: "0123456789abcdef" }],
      [{ ...entry(), origin: "plugin" }],
      [{ ...entry(), toolName: "x".repeat(bounds.maxReviewEntryToolNameBytes + 1) }],
      [{ review: entry().review, origin: "harness" }],
    ])
      expect(() => conversationView(listing(broken), CONVERSATION)).toThrow()
  })

  it("accepts an image-only message whose waiting input names the same images", () => {
    const value = view()
    value.messages[0]!.userText = ""
    value.pending[0]!.text = ""
    Object.assign(value.messages[0]!, { attachments: [image()] })
    // Field order belongs to the serializer; the same image is the same image.
    Object.assign(value.pending[0]!, {
      attachments: [{ size: 3, mimeType: "image/png", digest: DIGEST }],
      files: [],
    })
    const checked = conversationView(value, CONVERSATION)
    expect(checked.messages[0]!.attachments).toEqual([image()])
  })

  it("rejects waiting images that contradict their queued message", () => {
    const value = view()
    Object.assign(value.messages[0]!, { attachments: [image()] })
    Object.assign(value.pending[0]!, { attachments: [image({ size: 4 })] })
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("Pending execution contradicts"),
    )
    const bounded = view()
    bounded.truncated = true
    Object.assign(bounded.pending[0]!, { attachments: [image()] })
    expect(() => conversationView(bounded, CONVERSATION)).not.toThrow()
  })

  it.each([
    ["an uppercase digest", { digest: `sha256:${"A".repeat(64)}` }],
    ["a bare hex digest", { digest: "0".repeat(64) }],
    ["a short digest", { digest: "sha256:00" }],
    ["a media type no message may carry", { mimeType: "image/svg+xml" }],
    ["a non-image media type", { mimeType: "application/pdf" }],
    ["an empty image", { size: 0 }],
    ["a fractional size", { size: 1.5 }],
    ["an image one byte over the schema's maximum", { size: 5_242_881 }],
    ["an unknown field", { bytes: "AAAA" }],
  ])("rejects a message image with %s", (_name, change) => {
    for (const where of ["messages", "pending"] as const) {
      const value = view()
      value.truncated = true
      Object.assign(value[where][0]!, { attachments: [{ ...image(), ...change }] })
      expect(() => conversationView(value, CONVERSATION)).toThrow(
        refusedFor("attachments"),
      )
    }
  })

  it("rejects more images, or more image bytes, than one message may carry", () => {
    const eleven = view()
    eleven.truncated = true
    Object.assign(eleven.messages[0]!, {
      attachments: Array.from({ length: 11 }, () => image()),
    })
    expect(() => conversationView(eleven, CONVERSATION)).toThrow(refusedFor("at most 10"))

    const heavy = view()
    heavy.truncated = true
    Object.assign(heavy.messages[0]!, {
      attachments: Array.from({ length: 3 }, () => image({ size: 4 * 1024 * 1024 })),
    })
    expect(() => conversationView(heavy, CONVERSATION)).toThrow(
      refusedFor("bytes of images"),
    )

    const exact = view()
    exact.truncated = true
    Object.assign(exact.messages[0]!, {
      attachments: Array.from({ length: 2 }, () => image({ size: 5 * 1024 * 1024 })),
    })
    expect(() => conversationView(exact, CONVERSATION)).not.toThrow()
  })

  it("requires attachments and the image capability rather than assuming them", () => {
    const message = view()
    delete (message.messages[0] as { attachments?: unknown }).attachments
    expect(() => conversationView(message, CONVERSATION)).toThrow(
      refusedFor("attachments"),
    )

    const pending = view()
    delete (pending.pending[0] as { attachments?: unknown }).attachments
    expect(() => conversationView(pending, CONVERSATION)).toThrow(
      refusedFor("attachments"),
    )

    const capability = view()
    delete (capability.capabilities as { imageInput?: boolean }).imageInput
    expect(() => conversationView(capability, CONVERSATION)).toThrow(
      refusedFor("imageInput"),
    )

    const truthy = view()
    Object.assign(truthy.capabilities, { imageInput: "true" })
    expect(() => conversationView(truthy, CONVERSATION)).toThrow(refusedFor("imageInput"))

    const missingFeatures = view()
    delete (missingFeatures.capabilities as { agentFeatures?: unknown }).agentFeatures
    expect(() => conversationView(missingFeatures, CONVERSATION)).toThrow(
      refusedFor("Invalid conversation response"),
    )

    const contradictoryFeature = view()
    Object.assign(contradictoryFeature.capabilities.agentFeatures, {
      preToolPolicy: "supported_for_offered_permission_reviews",
    })
    expect(() => conversationView(contradictoryFeature, CONVERSATION)).toThrow(
      refusedFor("Invalid conversation state"),
    )
  })

  it("accepts the single current interaction display notice contract", () => {
    const value = {
      ...view(),
      interactionViewError: "Use Stop to cancel pending interactions.",
    }
    expect(conversationView(value, CONVERSATION).interactionViewError).toBe(
      value.interactionViewError,
    )
    expect(() =>
      conversationView({ ...view(), permissionViewError: "old field" }, CONVERSATION),
    ).toThrow()
  })

  it("rejects unknown fields in receipts and control results", () => {
    expect(() => conversationId({ conversationId: "c", extra: true }, "c")).toThrow()
    expect(() =>
      conversationReceipt({ executionId: "e", disposition: "queued", extra: true }, "e"),
    ).toThrow()
    expect(() =>
      conversationMutation({ requestId: "r", applied: true, extra: true }, "r"),
    ).toThrow()
    expect(() =>
      conversationReorder({ requestId: "r", outcome: "applied", extra: true }, "r"),
    ).toThrow()
  })
})

describe("a tool's kind", () => {
  const withKind = (kind: unknown) => {
    const value = view()
    value.tools = [{ ...value.tools[0]!, kind } as (typeof value.tools)[number]]
    return value
  }

  it.each(["", "read", "edit", "search", "execute", "switch_mode", "other"])(
    "accepts the provider's category %j",
    (kind) => {
      expect(() => conversationView(withKind(kind), CONVERSATION)).not.toThrow()
    },
  )

  it.each([["guess"], [7], [null]])(
    "rejects %j, which the schema does not name",
    (kind) => {
      expect(() => conversationView(withKind(kind), CONVERSATION)).toThrow()
    },
  )

  it("rejects a tool that leaves it out", () => {
    const value = view()
    const { kind: _kind, ...tool } = value.tools[0]!
    value.tools = [tool as (typeof value.tools)[number]]
    // Required, not optional: a gateway that stopped sending it has changed shape.
    expect(() => conversationView(value, CONVERSATION)).toThrow(
      refusedFor("Invalid conversation kind"),
    )
  })
})

it("accepts typed authentication only on a failed turn and rejects untyped values", () => {
  const sample = view()
  const refused = {
    ...sample,
    messages: [
      {
        ...sample.messages[1],
        parts: [],
        status: "failed",
        authenticationRequired: true,
      },
    ],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  }
  expect(conversationView(refused, CONVERSATION).messages[0].authenticationRequired).toBe(
    true,
  )
  expect(() =>
    conversationView(
      { ...refused, messages: [{ ...refused.messages[0], status: "completed" }] },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/authentication refusal/))
  expect(() =>
    conversationView(
      {
        ...refused,
        messages: [{ ...refused.messages[0], authenticationRequired: "true" }],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/authenticationRequired/))
  const independent = {
    ...refused,
    messages: [
      {
        ...refused.messages[0],
        requiredWorkFailed: true,
        error: "The turn could not complete all required work.",
      },
    ],
  }
  expect(conversationView(independent, CONVERSATION).messages[0].requiredWorkFailed).toBe(
    true,
  )
  expect(() =>
    conversationView(
      {
        ...independent,
        messages: [{ ...independent.messages[0], requiredWorkFailed: "true" }],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/requiredWorkFailed/))
  expect(() =>
    conversationView(
      {
        ...independent,
        messages: [{ ...independent.messages[0], authenticationRequired: undefined }],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/required-work failure/))
  expect(() =>
    conversationView(
      {
        ...independent,
        messages: [{ ...independent.messages[0], error: undefined }],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/required-work failure/))
})

it("accepts required work beside a usage limit on a failed turn", () => {
  const sample = view()
  const limited = {
    ...sample,
    messages: [
      {
        ...sample.messages[1],
        parts: [],
        status: "failed",
        error: "The turn could not complete all required work.",
        requiredWorkFailed: true,
        usageLimit: {
          provider: "claude",
          recovery: "timed_reset",
          resetsAtMs: 1_800_000_000_000,
        },
      },
    ],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  }
  const message = conversationView(limited, CONVERSATION).messages[0]
  expect(message?.requiredWorkFailed).toBe(true)
  expect(message?.usageLimit).toMatchObject({
    provider: "claude",
    recovery: "timed_reset",
    resetsAtMs: 1_800_000_000_000,
  })
  expect(message?.authenticationRequired).toBeUndefined()
  expect(() =>
    conversationView(
      {
        ...limited,
        messages: [{ ...limited.messages[0], error: undefined }],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/required-work failure/))
  expect(() =>
    conversationView(
      {
        ...limited,
        messages: [
          {
            ...limited.messages[0],
            usageLimit: undefined,
          },
        ],
      },
      CONVERSATION,
    ),
  ).toThrow(refusedFor(/required-work failure/))
})

it("accepts a joined reply, a long message and many calls up to the frame's own bound", () => {
  // Streamed chunks join into one part and nothing caps a reply's text, so a
  // part, a message and a turn's calls are bounded by the frame alone.
  const sample = view()
  const reply = "w".repeat(50_000)
  const long = {
    ...sample,
    // The view's tool states are bounded; calls past them mark it truncated.
    truncated: true,
    messages: [
      {
        ...sample.messages[1],
        turn: 0,
        userText: "u".repeat(40_000),
        parts: [
          { offset: 0, kind: "text", text: reply, toolId: "", noticeId: "" },
          ...Array.from({ length: 600 }, (_, index) => ({
            offset: index + 1,
            kind: "tool",
            text: "",
            toolId: `tool-${index}`,
            noticeId: "",
          })),
        ],
      },
    ],
    pending: [],
    tools: [],
  }
  const read = conversationView(long, CONVERSATION).messages[0]!
  expect(read.parts[0]?.text).toBe(reply)
  expect(read.parts).toHaveLength(601)
  expect(read.userText).toHaveLength(40_000)
})

it("accepts the inclusive reset bound the schema publishes", () => {
  const sample = view()
  const limited = (resetsAtMs: number) => ({
    ...sample,
    messages: [
      {
        ...sample.messages[1],
        parts: [],
        status: "failed",
        error: "Usage limit reached.",
        usageLimit: {
          provider: "claude",
          recovery: "timed_reset",
          resetsAtMs,
        },
      },
    ],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  })
  expect(
    conversationView(limited(4_102_444_800_000), CONVERSATION).messages[0]?.usageLimit
      ?.resetsAtMs,
  ).toBe(4_102_444_800_000)
  expect(
    conversationView(limited(1_704_067_200_000), CONVERSATION).messages[0]?.usageLimit
      ?.resetsAtMs,
  ).toBe(1_704_067_200_000)
  expect(() => conversationView(limited(4_102_444_800_001), CONVERSATION)).toThrow(
    refusedFor(/reset instant/),
  )
  expect(() => conversationView(limited(1_704_067_199_999), CONVERSATION)).toThrow(
    refusedFor(/reset instant/),
  )
})

function protocolFile(path: string) {
  return JSON.parse(
    readFileSync(
      new URL(`../../../../protocol/product/${path}`, import.meta.url),
      "utf8",
    ),
  )
}

describe("the view's lease", () => {
  const withLease = (lease: unknown) => ({ ...view(), lease })

  it("accepts every state the schema publishes, with the fields that go with it", () => {
    const leases = [
      {
        state: "live",
        revision: 1,
        environment: "here",
        sandbox: "harness_default",
        droppedEvents: 0,
      },
      {
        state: "live",
        revision: 1,
        environment: "here",
        sandbox: "none",
        droppedEvents: 0,
        commands: 4,
      },
      {
        state: "ending",
        revision: 2,
        environment: "here",
        sandbox: "harness_default",
        cause: "closed",
        droppedEvents: 0,
        commands: 1,
      },
      {
        state: "ended",
        revision: 2,
        environment: "here",
        sandbox: "harness_default",
        cause: "lost",
        cleanup: "not_held",
        droppedEvents: 3,
      },
      {
        state: "ended",
        revision: 3,
        environment: "here",
        sandbox: "harness_default",
        cause: "idle",
        cleanup: "confirmed",
        droppedEvents: 0,
      },
      {
        state: "interrupted",
        revision: 2,
        environment: "here",
        sandbox: "harness_default",
        cause: "stopped",
        cleanup: "forced",
        droppedEvents: 0,
      },
      {
        state: "interrupted",
        revision: 2,
        environment: "here",
        sandbox: "harness_default",
        cause: "lost",
        droppedEvents: 1,
      },
      {
        state: "refused",
        revision: 1,
        environment: "here",
        sandbox: "harness_default",
        refusal: "sandbox_unavailable",
        droppedEvents: 0,
      },
      { state: "unreadable", droppedEvents: 0 },
    ]
    for (const lease of leases)
      expect(conversationView(withLease(lease), CONVERSATION).lease).toEqual(lease)
    expect(conversationView(view(), CONVERSATION).lease).toBeUndefined()
  })

  const live = {
    state: "live",
    revision: 1,
    environment: "here",
    sandbox: "harness_default",
    droppedEvents: 0,
  }
  const ended = { ...live, state: "ended", cause: "closed", cleanup: "confirmed" }
  const refusedLease = {
    ...live,
    state: "refused",
    refusal: "sandbox_unavailable",
  }

  it("refuses anything outside the published shape", () => {
    expect(() =>
      conversationView(withLease({ ...live, holder: "elsewhere" }), CONVERSATION),
    ).toThrow(refusedFor(/unknown fields/))
    const refused: [unknown, RegExp][] = [
      [{ state: "paused", droppedEvents: 0 }, /lease state/],
      [{ droppedEvents: 0 }, /lease state/],
      [{ ...live, environment: "remote" }, /lease environment/],
      [{ ...live, sandbox: "container" }, /lease sandbox/],
      [{ ...live, cause: "toString" }, /lease cause/],
      [{ ...live, cleanup: "no_process" }, /lease cleanup/],
      [{ ...live, refusal: "busy" }, /lease refusal/],
      [{ ...live, revision: 0 }, /lease revision/],
      [{ ...live, revision: 1.5 }, /lease revision/],
      [{ state: "live" }, /lease droppedEvents/],
      [{ ...live, droppedEvents: -1 }, /lease droppedEvents/],
      [{ ...live, droppedEvents: Number.MAX_SAFE_INTEGER + 1 }, /lease droppedEvents/],
      [{ ...live, commands: 0 }, /lease commands/],
      [{ ...live, commands: 5 }, /lease commands/],
      [{ ...live, commands: 1.5 }, /lease commands/],
      [null, /Invalid conversation response/],
    ]
    for (const [lease, error] of refused)
      expect(() => conversationView(withLease(lease), CONVERSATION)).toThrow(
        refusedFor(error),
      )
  })

  it("refuses a lease whose fields contradict its state", () => {
    const { revision: _revision, ...unnumbered } = live
    const { cause: _cause, ...causeless } = ended
    const { cleanup: _cleanup, ...uncleaned } = ended
    const { refusal: _refusal, ...unexplained } = refusedLease
    const contradictions: [unknown, RegExp][] = [
      [{ ...live, cause: "closed" }, /lease cause/],
      [{ ...live, cleanup: "confirmed" }, /lease cleanup/],
      [{ ...live, droppedEvents: 1 }, /lease droppedEvents/],
      [{ ...ended, commands: 1 }, /lease commands/],
      [{ ...refusedLease, commands: 1 }, /lease commands/],
      [unnumbered, /lease revision/],
      [{ ...live, state: "ending" }, /lease cause/],
      [
        { ...live, state: "ending", cause: "closed", cleanup: "confirmed" },
        /lease cleanup/,
      ],
      [
        { ...live, state: "ending", cause: "closed", droppedEvents: 2 },
        /lease droppedEvents/,
      ],
      [causeless, /lease cause/],
      [uncleaned, /lease cleanup/],
      [{ ...ended, refusal: "sandbox_unavailable" }, /lease refusal/],
      [{ ...live, state: "interrupted" }, /lease cause/],
      [unexplained, /lease refusal/],
      [{ ...refusedLease, cause: "closed" }, /lease cause/],
      [{ ...refusedLease, droppedEvents: 1 }, /lease droppedEvents/],
      [{ state: "unreadable", revision: 4, droppedEvents: 0 }, /lease revision/],
      [
        { state: "unreadable", environment: "here", droppedEvents: 0 },
        /lease environment/,
      ],
      [{ state: "unreadable", droppedEvents: 1 }, /lease droppedEvents/],
    ]
    for (const [lease, error] of contradictions)
      expect(
        () => conversationView(withLease(lease), CONVERSATION),
        JSON.stringify(lease),
      ).toThrow(refusedFor(error))
  })

  it("knows every field and value the schema gives a view and its lease", () => {
    const defs = protocolFile("v1.json").$defs
    // A field the schema adds to the view is one the validator must know, or
    // every view that carries it is refused as unknown.
    for (const key of Object.keys(defs.ConversationView.properties)) {
      let error: unknown
      try {
        conversationView({ ...view(), [key]: undefined }, CONVERSATION)
      } catch (caught) {
        error = caught
      }
      expect(String(error), key).not.toMatch(/unknown fields/)
    }
    expect(conversationView(view(), CONVERSATION).model).toBe("claude-sonnet-5")
    const { model: _omitted, ...withoutModel } = view()
    expect(() => conversationView(withoutModel, CONVERSATION)).toThrow(
      refusedFor(/Invalid conversation model/),
    )
    const properties = defs.ConversationLease.properties as Record<
      string,
      { enum?: string[] }
    >
    // Each value on a lease whose state carries that field.
    const carriers: Record<string, Record<string, unknown>> = {
      cause: ended,
      cleanup: ended,
      refusal: refusedLease,
    }
    const states: Record<string, Record<string, unknown>> = {
      live,
      ending: { ...live, state: "ending", cause: "closed" },
      ended,
      interrupted: { ...live, state: "interrupted", cause: "lost" },
      refused: refusedLease,
      unreadable: { state: "unreadable", droppedEvents: 0 },
    }
    for (const [key, schema] of Object.entries(properties)) {
      for (const value of schema.enum ?? []) {
        // An SSH or paired environment names its host.
        const host =
          key === "environment" && value === "ssh"
            ? { host: "devbox" }
            : key === "environment" && value === "peer"
              ? { host: `peer:${"ab".repeat(32)}` }
              : {}
        const sample =
          key === "state"
            ? states[value]
            : { ...(carriers[key] ?? live), [key]: value, ...host }
        expect(sample, value).toBeDefined()
        expect(conversationView(withLease(sample), CONVERSATION).lease).toEqual(sample)
      }
    }
  })

  it("holds a lease's host to its SSH or paired environment", () => {
    const there = { ...live, environment: "ssh", host: "me@devbox" }
    expect(conversationView(withLease(there), CONVERSATION).lease).toEqual(there)
    const paired = { ...live, environment: "peer", host: `peer:${"ab".repeat(32)}` }
    expect(conversationView(withLease(paired), CONVERSATION).lease).toEqual(paired)
    for (const contradiction of [
      { ...live, environment: "ssh" },
      { ...live, environment: "ssh", host: "" },
      { ...live, environment: "ssh", host: "d".repeat(254) },
      { ...live, environment: "here", host: "devbox" },
      { ...live, environment: "peer" },
      { ...live, environment: "peer", host: "devbox" },
      { ...live, environment: "peer", host: "peer:XYZ" },
      { ...live, environment: "peer", host: `peer:${"AB".repeat(32)}` },
      { ...live, environment: "peer", host: `peer:${"ab".repeat(31)}` },
      { ...live, environment: "peer", host: `peer:${"ab".repeat(33)}` },
      { ...live, environment: "peer", host: `${"ab".repeat(32)}` },
    ])
      expect(() => conversationView(withLease(contradiction), CONVERSATION)).toThrow()
  })

  it("accepts the view a real gateway serves for a leased conversation", () => {
    // The gateway's own conversation.read answer, written by its test
    // (`read_joins_the_fixed_selection_to_the_authenticated_catalog`), never by hand.
    const served = protocolFile("samples/conversation-read.json")
    const parsed = conversationView(served, served.conversationId)
    expect(parsed.lease?.state).toBe("live")
  })
})

describe("the view's artifacts", () => {
  const artifact = {
    artifactId: "0f".repeat(16),
    version: 1,
    source: { kind: "lease", lease: "lease-1" },
    actor: { kind: "agent", person: "owner", surface: "panel", executionId: "running" },
    recordedAt: 1_700_000_000_000,
    executionId: "running",
    name: "report.pdf",
    digest: `sha256:${"0f".repeat(32)}`,
    mimeType: "application/pdf",
    size: 2048,
    commentId: "0e".repeat(16),
  }
  const withArtifacts = (artifacts: unknown, artifactsTotal?: number) => ({
    ...view(),
    artifacts,
    artifactsTotal: artifactsTotal ?? (Array.isArray(artifacts) ? artifacts.length : 0),
  })

  it("carries how many were published in all, never fewer than it lists", () => {
    expect(
      conversationView(withArtifacts([artifact], 200), CONVERSATION).artifactsTotal,
    ).toBe(200)
    for (const total of [0, -1, 1.5, 2 ** 32])
      expect(() =>
        conversationView(withArtifacts([artifact, artifact], total), CONVERSATION),
      ).toThrow(refusedFor(/artifacts total/))
  })

  it("carries that its artifacts could not be read", () => {
    const unread = { ...withArtifacts([]), artifactsUnread: true }
    expect(conversationView(unread, CONVERSATION).artifactsUnread).toBe(true)
    expect(() =>
      conversationView({ ...unread, artifactsUnread: "yes" }, CONVERSATION),
    ).toThrow()
  })

  it("accepts the published shape, the newest 64 at most", () => {
    const listed = [
      artifact,
      {
        ...artifact,
        executionId: undefined,
        actor: { kind: "agent", person: "owner", surface: "panel" },
      },
      { ...artifact, name: "😀".repeat(63) + "abc", size: 64 * 1024 * 1024 },
      {
        ...artifact,
        version: 2,
        source: { kind: "person" },
        actor: { kind: "person", person: "owner", surface: "panel", personName: "Owner" },
        executionId: undefined,
      },
      {
        ...artifact,
        source: { kind: "app", app: "student-workspace" },
        actor: { kind: "person", person: "owner", surface: "app" },
        executionId: undefined,
      },
    ]
    expect(conversationView(withArtifacts(listed), CONVERSATION).artifacts).toEqual(
      listed,
    )
    expect(
      conversationView(withArtifacts(Array(64).fill(artifact)), CONVERSATION).artifacts,
    ).toHaveLength(64)
  })

  it("refuses a view without its list, or a list past its bound", () => {
    expect(() => conversationView(withArtifacts(undefined), CONVERSATION)).toThrow(
      refusedFor(/conversation artifacts/),
    )
    expect(() =>
      conversationView(withArtifacts(Array(65).fill(artifact)), CONVERSATION),
    ).toThrow(refusedFor(/conversation artifacts/))
  })

  it("refuses an artifact outside the published shape", () => {
    const refused: [unknown, RegExp][] = [
      ["report.pdf", /Invalid conversation response/],
      [{ ...artifact, path: "/outbox/1" }, /unknown fields/],
      [{ ...artifact, executionId: "" }, /executionId/],
      [{ ...artifact, artifactId: "0F".repeat(16) }, /artifactId/],
      [{ ...artifact, artifactId: undefined }, /artifactId/],
      [{ ...artifact, version: 0 }, /version/],
      [{ ...artifact, version: bounds.maxArtifactVersions + 1 }, /version/],
      [{ ...artifact, executionId: "other" }, /actor/],
      [
        {
          ...artifact,
          source: { kind: "person" },
          actor: {
            kind: "person",
            person: "owner",
            surface: "panel",
            executionId: "running",
          },
        },
        /actor/,
      ],
      [
        { ...artifact, actor: { kind: "agent", person: "owner", surface: "panel" } },
        /actor/,
      ],
      [
        { ...artifact, actor: { ...artifact.actor, personName: "é".repeat(65) } },
        /personName/,
      ],
      [{ ...artifact, source: { kind: "lease" } }, /lease/],
      [{ ...artifact, source: { kind: "lease", lease: "l".repeat(129) } }, /lease/],
      [{ ...artifact, source: { kind: "person", lease: "lease-1" } }, /source/],
      [
        { ...artifact, source: { kind: "lease", lease: "lease-1", app: "notes" } },
        /source/,
      ],
      [
        {
          ...artifact,
          source: { kind: "app" },
          actor: { kind: "person", person: "owner", surface: "app" },
          executionId: undefined,
        },
        /app/,
      ],
      [
        {
          ...artifact,
          source: { kind: "app", app: "a".repeat(65) },
          actor: { kind: "person", person: "owner", surface: "app" },
          executionId: undefined,
        },
        /app/,
      ],
      [{ ...artifact, actor: { ...artifact.actor, kind: "person" } }, /actor/],
      [{ ...artifact, recordedAt: -1 }, /recordedAt/],
      [{ ...artifact, name: "" }, /name/],
      [{ ...artifact, name: "😀".repeat(63) + "abcd" }, /name/],
      [{ ...artifact, digest: `sha256:${"0F".repeat(32)}` }, /artifact digest/],
      [{ ...artifact, mimeType: "Application/PDF" }, /artifact mimeType/],
      [{ ...artifact, size: 0 }, /artifact size/],
      [{ ...artifact, size: 64 * 1024 * 1024 + 1 }, /artifact size/],
      [{ ...artifact, size: 1.5 }, /artifact size/],
      [{ ...artifact, commentId: "not-a-thread" }, /artifact commentId/],
      [{ ...artifact, commentId: "0E".repeat(16) }, /artifact commentId/],
    ]
    for (const [item, error] of refused)
      expect(
        () => conversationView(withArtifacts([item]), CONVERSATION),
        JSON.stringify(item),
      ).toThrow(refusedFor(error))
  })

  it("knows every field the schema gives an artifact", () => {
    const defs = protocolFile("v1.json").$defs
    const keys = Object.keys(defs.ConversationArtifact.properties).sort()
    expect(keys).toEqual(Object.keys(artifact).sort())
  })
})

describe("a share's policy revision", () => {
  it("is bounded as the schema states, for what a change names and what a share answers", () => {
    const defs = protocolFile("v1.json").$defs
    for (const params of ["ConversationShareParams", "ConversationUnshareParams"])
      expect(defs[params].properties.expectedPolicyRevision.maximum, params).toBe(
        maxPolicyRevision,
      )
    expect(defs.ConversationShareResult.properties.policyRevision.maximum).toBe(
      maxPolicyRevision,
    )
    for (const params of ["ConversationShareParams", "ConversationUnshareParams"])
      expect(defs[params].properties.expectedPolicyRevision.minimum, params).toBe(
        minExpectedPolicyRevision,
      )
    // A share answers, and a grant is listed at, a revision the journal gave, never 0.
    expect(defs.ConversationShareResult.properties.policyRevision.minimum).toBe(
      minPolicyRevision,
    )
    expect(defs.ConversationShare.properties.policyRevision.minimum).toBe(
      minPolicyRevision,
    )
  })
})

it("correlates pending uploaded input across every original fact and ignores JSON key order", () => {
  const file = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "application/pdf",
    size: 12,
    name: "report.pdf",
  }
  const value = view()
  Object.assign(value.messages[0]!, { userText: "", uploads: [file] })
  Object.assign(value.pending[0]!, {
    text: "",
    uploads: [
      { name: file.name, size: file.size, mimeType: file.mimeType, digest: file.digest },
    ],
  })
  expect(() => conversationView(value, CONVERSATION)).not.toThrow()
  for (const replacement of [
    { name: "other.pdf" },
    { size: 13 },
    { mimeType: "text/plain" },
    { digest: `sha256:${"b".repeat(64)}` },
  ]) {
    const changed = structuredClone(value)
    Object.assign(changed.pending[0]!, { uploads: [{ ...file, ...replacement }] })
    expect(() => conversationView(changed, CONVERSATION)).toThrow(
      refusedFor("Pending execution contradicts"),
    )
  }
  const bad = structuredClone(value)
  Object.assign(bad.messages[0]!, { uploads: [{ ...file, name: "../escape" }] })
  expect(() => conversationView(bad, CONVERSATION)).toThrow(refusedFor("filename"))
})

it("keeps a non-whitespace Unicode filename accepted by phone and SDK", () => {
  const value = view()
  Object.assign(value.messages[0]!, {
    uploads: [{ digest: DIGEST, mimeType: "text/plain", size: 1, name: "\uFEFF" }],
  })
  Object.assign(value.pending[0]!, {
    uploads: [{ digest: DIGEST, mimeType: "text/plain", size: 1, name: "\uFEFF" }],
  })
  expect(conversationView(value, CONVERSATION).messages[0]?.uploads?.[0]?.name).toBe(
    "\uFEFF",
  )
})

describe("the view's machine setup", () => {
  const withSetup = (setup: unknown) => ({ ...view(), setup })
  const running = {
    state: "running",
    executionId: "turn-1",
    steps: [
      { step: "waking", startedAtMs: 1, endedAtMs: 2 },
      { step: "connecting", startedAtMs: 2 },
    ],
  }

  it("keeps each step of getting the conversation's cloud machine ready", () => {
    const ready = {
      state: "ready",
      steps: [{ step: "creating", startedAtMs: 1, endedAtMs: 9 }],
    }
    expect(conversationView(withSetup([ready, running]), CONVERSATION).setup).toEqual([
      ready,
      running,
    ])
    expect(conversationView(view(), CONVERSATION).setup).toBeUndefined()
  })

  it("refuses a setup that is not one the gateway can say", () => {
    const refused: [unknown, RegExp][] = [
      [[], /setup/],
      [[running, running, running], /setup/],
      [[{ ...running, state: "paused" }], /conversation state/],
      [[{ ...running, steps: [] }], /setup steps/],
      [
        [{ ...running, steps: [{ step: "booting", startedAtMs: 1 }] }],
        /conversation step/,
      ],
      [[{ ...running, steps: [{ step: "waking", startedAtMs: -1 }] }], /startedAtMs/],
      [[{ ...running, extra: 1 }], /unknown fields/],
    ]
    for (const [setup, error] of refused)
      expect(() => conversationView(withSetup(setup), CONVERSATION)).toThrow(
        refusedFor(error),
      )
  })
})

it("spec_agent_021_antigravity_limit_plan_row reads the plan and refuses a link that is not https", () => {
  const sample = view()
  const limited = (usageLimit: Record<string, unknown>) => ({
    ...sample,
    messages: [
      {
        ...sample.messages[1],
        parts: [],
        status: "failed",
        error: "Usage limit reached",
        usageLimit: { provider: "antigravity", recovery: "unknown", ...usageLimit },
      },
    ],
    pending: [],
    permissions: [],
    questions: [],
    tools: [],
  })
  const plan = {
    planName: "Google AI Pro",
    upgradeUrl: "https://antigravity.google/g1-upgrade",
  }
  expect(
    conversationView(limited(plan), CONVERSATION).messages[0]?.usageLimit,
  ).toMatchObject(plan)
  for (const bad of [
    { planName: "Google AI Pro", upgradeUrl: "javascript:alert(1)" },
    { upgradeUrl: "https://antigravity.google/g1-upgrade" },
    { planName: "" },
  ])
    expect(() => conversationView(limited(bad), CONVERSATION)).toThrow()
  for (const upgradeUrl of upgradeUrls.kept)
    expect(
      conversationView(limited({ planName: "Google AI Pro", upgradeUrl }), CONVERSATION)
        .messages[0]?.usageLimit?.upgradeUrl,
    ).toBe(upgradeUrl)
  for (const upgradeUrl of upgradeUrls.refused)
    expect(() =>
      conversationView(limited({ planName: "Google AI Pro", upgradeUrl }), CONVERSATION),
    ).toThrow()
})

describe("decision words kept", () => {
  it("trims, keeps words within the outcome's byte bound, and cuts longer ones on a character boundary as the gateway does", () => {
    expect(decisionWordsKept("  Ship it  ", "decided")).toBe("Ship it")
    expect(decisionWordsKept("a".repeat(1500), "returned")).toBe("a".repeat(1024))
    const cut = decisionWordsKept(`${"a".repeat(1023)}é and more`, "returned")
    expect(cut).toBe("a".repeat(1023))
    expect(
      new TextEncoder().encode(decisionWordsKept("😀".repeat(400), "decided")).length,
    ).toBe(1024)
  })
})

describe("decision schema string validation", () => {
  const askId = "a".repeat(32)
  const totals = {
    decided: 1,
    byYou: 1,
    byHelper: 0,
    against: 0,
    sentBack: 0,
    guessed: 0,
    predicted: 0,
    rules: 0,
  }
  const overview = (overrides: Record<string, unknown> = {}) => ({
    days: [{ dayMs: 86_400_000, byYou: 1, byHelper: 0 }],
    totals,
    projects: [
      {
        projectId: "payments",
        name: "payments",
        totals,
        vision: false,
      },
    ],
    recent: [
      {
        askId,
        question: "Ship Friday?",
        answer: "Wait",
        by: "you",
        against: false,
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
    ...overrides,
  })

  it("validates DecisionProjectSummary.name by Unicode code-point count", () => {
    for (const name of ["語".repeat(50), "語".repeat(80), "語".repeat(128)]) {
      const parsed = decisionOverview(
        overview({
          projects: [{ projectId: "payments", name, totals, vision: false }],
        }),
      )
      expect(parsed.projects[0]?.name).toBe(name)
    }
    for (const name of ["", "a".repeat(129), "語".repeat(129)]) {
      expect(() =>
        decisionOverview(
          overview({
            projects: [{ projectId: "payments", name, totals, vision: false }],
          }),
        ),
      ).toThrow("Invalid conversation name")
    }
  })

  it("enforces DecisionRecentRow.answer minLength and UTF-8 byte bounds", () => {
    expect(
      decisionOverview(
        overview({
          recent: [
            {
              askId,
              question: "Ship Friday?",
              answer: "語".repeat(341),
              by: "you",
              against: false,
              canShowAnyway: false,
            },
          ],
        }),
      ).recent[0]?.answer,
    ).toBe("語".repeat(341))
    for (const answer of ["", "語".repeat(342)]) {
      expect(() =>
        decisionOverview(
          overview({
            recent: [
              {
                askId,
                question: "Ship Friday?",
                answer,
                by: "you",
                against: false,
                canShowAnyway: false,
              },
            ],
          }),
        ),
      ).toThrow("Invalid conversation answer")
    }
  })

  it("requires canShowAnyway on every recent row and notesTruncated on the overview", () => {
    const parsed = decisionOverview(
      overview({
        recent: [
          {
            askId,
            question: "Ship Friday?",
            answer: "Read the rule",
            by: "sent-back",
            against: false,
            canShowAnyway: true,
          },
        ],
        notesTruncated: true,
      }),
    )
    expect(parsed.recent[0]?.canShowAnyway).toBe(true)
    expect(parsed.notesTruncated).toBe(true)
    expect(parsed.truncated).toBe(false)
    expect(() => decisionOverview(overview({ notesTruncated: undefined }))).toThrow()
    expect(() =>
      decisionOverview(
        overview({
          recent: [
            { askId, question: "Q?", answer: "A", by: "sent-back", against: false },
          ],
        }),
      ),
    ).toThrow()
  })

  it("applies schema bounds and patterns across decision overview, log, and explain", () => {
    expect(() =>
      decisionOverview(
        overview({
          recent: [
            {
              askId: "not-a-hex-ask-id",
              question: "Ship Friday?",
              answer: "Wait",
              by: "you",
              against: false,
              canShowAnyway: false,
            },
          ],
        }),
      ),
    ).toThrow("Invalid conversation askId")
    expect(() =>
      decisionExplain({ askId: "not-a-hex-ask-id", reason: "Because", explainedAtMs: 1 }),
    ).toThrow("Invalid conversation askId")
    expect(
      decisionLog({
        rows: [],
        cursor: "語".repeat(80),
      }).cursor,
    ).toBe("語".repeat(80))
    expect(() =>
      decisionLog({
        rows: [],
        cursor: "語".repeat(129),
      }),
    ).toThrow("Invalid conversation cursor")
  })

  it("validates OwnerAsk kind=rule and basis=rule assumptions with schema bounds", () => {
    const baseAsk = {
      askId,
      question: "Make this a rule?",
      choices: [
        { label: "Make it a rule", consequence: "Followed automatically." },
        { label: "Ask me each time", consequence: "Declines this rule." },
      ],
      recommended: 0,
      reason: "Agents guessed twice.",
      askedAtMs: 1_700_000_000_000,
    }
    const ruleQuestion = conversationDecisions({
      decisions: [{ ask: { ...baseAsk, kind: "rule", autoPick: "never" } }],
      complete: true,
    })
    expect(ruleQuestion.decisions[0]?.ask.kind).toBe("rule")

    expect(() =>
      conversationDecisions({
        decisions: [{ ask: { ...baseAsk, kind: "rule", autoPick: "allowed" } }],
        complete: true,
      }),
    ).toThrow("Invalid conversation rule ask")

    expect(() =>
      conversationDecisions({
        decisions: [{ ask: { ...baseAsk, kind: "other" } }],
        complete: true,
      }),
    ).toThrow("Invalid conversation kind")

    const withRuleBasis = conversationDecisions({
      decisions: [
        {
          ask: {
            ...baseAsk,
            assumptions: [
              {
                text: "語".repeat(66),
                basis: "rule",
                rule: { id: "rul_payments_order", rev: 2 },
              },
              { text: "A guess", basis: "guess" },
            ],
          },
        },
      ],
      complete: true,
    })
    expect(withRuleBasis.decisions[0]?.ask.assumptions?.[0]).toEqual({
      text: "語".repeat(66),
      basis: "rule",
      rule: { id: "rul_payments_order", rev: 2 },
    })

    expect(() =>
      conversationDecisions({
        decisions: [
          {
            ask: {
              ...baseAsk,
              assumptions: [
                {
                  text: "語".repeat(67),
                  basis: "guess",
                },
              ],
            },
          },
        ],
        complete: true,
      }),
    ).toThrow("Invalid conversation text")

    expect(() =>
      conversationDecisions({
        decisions: [
          {
            ask: {
              ...baseAsk,
              assumptions: [
                {
                  text: "Missing rev",
                  basis: "rule",
                  rule: { id: "rul_payments_order", rev: 0 },
                },
              ],
            },
          },
        ],
        complete: true,
      }),
    ).toThrow("Invalid conversation assumption rule rev")

    expect(() =>
      conversationDecisions({
        decisions: [
          {
            ask: {
              ...baseAsk,
              assumptions: [
                {
                  text: "Unexpected ref",
                  basis: "guess",
                  rule: { id: "rul_payments_order", rev: 1 },
                },
              ],
            },
          },
        ],
        complete: true,
      }),
    ).toThrow("Unexpected rule reference on non-rule assumption")
  })

  it("validates projectRules, ruleChange, decisionSetHelper, extended decisionOverview, and ruleChanged", () => {
    const source = {
      kind: "decision_ask" as const,
      label: "From decision",
      askId,
    }
    const rule = {
      id: "rul_order",
      projectId: "payments",
      text: "語".repeat(80),
      state: "confirmed" as const,
      rev: 2,
      source,
      updatedAtMs: 1_700_000_000_000,
      history: [
        {
          rev: 1,
          action: "confirm" as const,
          actor: "pe_owner",
          atMs: 1_700_000_000_000,
          text: "Keep order.",
        },
      ],
    }
    const proposal = {
      id: "prp_1",
      projectId: "payments",
      text: "Retry before alerting.",
      proposer: "helper",
      source,
      ruleId: "rul_order",
      baseRev: 1,
      stale: true,
      createdAtMs: 1_700_000_000_000,
    }

    const rulesRes = projectRules({
      projectId: "payments",
      rules: [rule],
      proposals: [proposal],
      truncated: true,
    })
    expect(rulesRes.rules).toHaveLength(1)
    expect(rulesRes.proposals[0]?.stale).toBe(true)
    expect(rulesRes.truncated).toBe(true)

    expect(() =>
      projectRules({
        projectId: "payments",
        rules: [rule],
        proposals: [proposal],
      }),
    ).toThrow()

    expect(() =>
      projectRules({
        projectId: "payments",
        rules: [{ ...rule, text: "語".repeat(81) }],
        proposals: [],
        truncated: false,
      }),
    ).toThrow("Invalid conversation text")

    expect(() =>
      projectRules({
        projectId: "payments",
        rules: [rule, rule],
        proposals: [],
        truncated: false,
      }),
    ).toThrow("Repeated project rule id")

    expect(() =>
      projectRules({
        projectId: "payments",
        rules: [{ ...rule, rev: 0 }],
        proposals: [],
        truncated: false,
      }),
    ).toThrow("Invalid project rule rev")

    expect(
      ruleChange({
        projectId: "payments",
        rule,
        proposal,
        askId,
        truncated: false,
      }),
    ).toEqual({
      projectId: "payments",
      rule,
      proposal,
      askId,
      truncated: false,
    })

    expect(
      ruleChange({
        projectId: "payments",
        rule,
        truncated: true,
      }),
    ).toEqual({
      projectId: "payments",
      rule,
      truncated: true,
    })

    expect(() =>
      ruleChange({
        projectId: "payments",
        rule,
      }),
    ).toThrow()

    expect(() =>
      ruleChange({
        projectId: "payments",
        truncated: "true",
      }),
    ).toThrow()

    expect(() =>
      ruleChange({
        projectId: "payments",
        askId: "bad-ask-id",
        truncated: false,
      }),
    ).toThrow("Invalid conversation askId")

    const baseFlags = {
      screen: true,
      sendBack: false,
      easyChoices: "wait" as const,
      easyAfterSeconds: 300,
      askWhy: true,
      ruleQuestions: true,
    }
    const ownFlags = {
      screen: true,
      sendBack: true,
      easyChoices: "wait" as const,
      easyAfterSeconds: 300,
      askWhy: false,
      ruleQuestions: true,
      agent: "claude",
      model: "claude-sonnet-4",
    }
    expect(
      decisionSetHelper({
        helper: {
          defaults: baseFlags,
          own: ownFlags,
          rev: 2,
        },
      }),
    ).toEqual({
      helper: {
        defaults: baseFlags,
        own: ownFlags,
        rev: 2,
      },
    })

    expect(() =>
      decisionSetHelper({
        helper: { defaults: baseFlags, rev: 0 },
      }),
    ).toThrow("Invalid decision helper rev")

    const extended = decisionOverview(
      overview({
        proposals: [proposal],
        guesses: [{ text: "Refund delay", count: 3 }],
        nextQuestion: {
          conversationId: CONVERSATION,
          askId,
          question: "Make refund delay a rule?",
        },
        helper: {
          defaults: baseFlags,
          own: { ...baseFlags, ruleQuestions: false },
          rev: 3,
        },
        notes: [
          {
            id: "note_1",
            text: "Prefers reversible changes.",
            source: "Learned from your decisions",
            projectId: "payments",
          },
        ],
      }),
    )
    expect(extended.proposals).toHaveLength(1)
    expect(extended.guesses).toEqual([{ text: "Refund delay", count: 3 }])
    expect(extended.nextQuestion?.askId).toBe(askId)
    expect(extended.helper.own?.ruleQuestions).toBe(false)
    expect(extended.notes).toHaveLength(1)

    expect(
      decisionHelperQueue({
        screening: 1,
        returned: [
          {
            conversationId: CONVERSATION,
            askId,
            question: "Use Redis?",
            why: "Already answered in rules.",
            atMs: 5_000,
          },
        ],
        answered: [],
        truncated: false,
      }),
    ).toMatchObject({ screening: 1, truncated: false })

    expect(
      decisionShowAnyway({
        ask: {
          askId,
          question: "Use Redis?",
          choices: [
            { label: "Redis", consequence: "Fast." },
            { label: "Postgres", consequence: "Simple." },
          ],
          recommended: 0,
          reason: "Fast.",
          askedAtMs: 5_000,
          shownAtMs: 5_000,
          stakes: "medium",
          whyYou: "Affects deployment footprint.",
        },
      }).ask.whyYou,
    ).toBe("Affects deployment footprint.")

    expect(decisionForgetNote({ deleted: true })).toEqual({ deleted: true })

    expect(() =>
      decisionOverview(
        overview({
          proposals: [proposal, { ...proposal, proposedText: "Different text" }],
        }),
      ),
    ).toThrow("Repeated project rule proposal id")

    expect(
      ruleChanged({
        projectId: "payments",
        ruleId: "rul_order",
        rev: 2,
      }),
    ).toEqual({
      projectId: "payments",
      ruleId: "rul_order",
      rev: 2,
    })

    expect(() =>
      ruleChanged({
        projectId: "",
        rev: 1,
      }),
    ).toThrow()
  })
})
