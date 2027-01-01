import { expect, it, vi } from "vitest"
import { agentTranscript } from "./transcript"
import { textContent, type Turn } from "../../model"
import type { ConversationView } from "../../application/view"

const turns: Turn[] = [
  {
    id: "user",
    from: "user",
    turnId: "run",
    content: textContent("Inspect"),
    receipt: "delivered",
  },
  {
    id: "answer",
    from: "assistant",
    turnId: "run",
    text: "  Done.\n",
    thought: "  Inspect first.\n",
    parts: [
      {
        offset: 0,
        kind: "thought",
        text: "  Inspect first.\n",
        toolId: "",
        noticeId: "",
      },
      { offset: 1, kind: "tool", text: "", toolId: "shell", noticeId: "" },
      { offset: 2, kind: "text", text: "  Done.\n", toolId: "", noticeId: "" },
    ],
    status: "completed",
  },
]
const tool: ConversationView["tools"][number] = {
  turnId: "run",
  toolId: "shell",
  title: "Shell",
  kind: "execute",
  status: "completed",
  input: JSON.stringify({ command: 'echo "hi"' }),
  details: "  <output>\n",
}

it("maps gateway data through the shared builder without duplicating the final answer", () => {
  const transcript = agentTranscript("chat", turns, [tool])
  expect(transcript.turns).toHaveLength(1)
  expect(transcript.turns[0]?.finalText).toBe("  Done.\n")
  expect(transcript.turns[0]?.toolCalls).toBe(1)
  expect(
    transcript.turns[0]?.work.some(
      (event) => "payload" in event && event.payload.type === "assistant_text",
    ),
  ).toBe(false)
  expect(transcript.events.map((event) => event.payload.type)).toEqual([
    "user_message",
    "reasoning",
    "tool_call_started",
    "tool_call_completed",
    "assistant_text",
    "turn_completed",
  ])
  expect(transcript.events.every((event) => event.ts === null)).toBe(true)
  expect(transcript.events[2]?.payload).toMatchObject({ input: JSON.parse(tool.input) })
  expect([...transcript.resultByCallId.values()][0]?.text).toBe(tool.details)
})
it("replaces polling snapshots without duplicate events or retained removed output", () => {
  const first = agentTranscript("chat", turns, [tool])
  const repeated = agentTranscript("chat", turns, [tool])
  expect(repeated.events).toEqual(first.events)
  const cleared = agentTranscript(
    "chat",
    [{ ...turns[0]! }, { ...turns[1]!, text: "", thought: "", parts: [] } as Turn],
    [],
  )
  expect(cleared.turns[0]?.toolCalls).toBe(0)
  expect(cleared.resultByCallId.size).toBe(0)
  expect(cleared.turns[0]?.finalText).toBeNull()
  expect(first.resultByCallId.size).toBe(1)
})
it("retains partial output without claiming completion and excludes waiting messages", () => {
  const transcript = agentTranscript(
    "chat",
    [
      turns[0]!,
      { ...turns[1]!, status: "running" } as Turn,
      { id: "queued", from: "user", receipt: "queued", content: textContent("Later") },
    ],
    [{ ...tool, status: "running" }],
  )
  expect(transcript.turns).toHaveLength(1)
  expect(transcript.turns[0]?.completed).toBeNull()
  expect(transcript.resultByCallId.size).toBe(0)
  expect(transcript.events[2]?.raw).toMatchObject({
    details: tool.details,
    status: "running",
  })
})
it("scopes reused provider tool IDs to their execution and preserves cancellation", () => {
  const second: Turn[] = [
    {
      id: "user2",
      from: "user",
      turnId: "run2",
      content: textContent("Again"),
      receipt: "delivered",
    },
    {
      id: "answer2",
      from: "assistant",
      turnId: "run2",
      text: "",
      status: "cancelled",
      parts: [{ offset: 0, kind: "tool", text: "", toolId: "shell", noticeId: "" }],
    },
  ]
  const transcript = agentTranscript(
    "chat",
    [...turns, ...second],
    [tool, { ...tool, turnId: "run2", status: "failed" }],
  )
  expect(transcript.turns).toHaveLength(2)
  expect(transcript.resultByCallId.size).toBe(2)
  expect(transcript.turns[1]?.completed?.payload).toMatchObject({
    status: "interrupted",
    terminalReason: "cancelled",
  })
})

it("places the shared answer after all injected steering inputs without fake failed turns", () => {
  const steered: Turn[] = [
    ...turns,
    {
      id: "steer-one",
      from: "user",
      turnId: "s1",
      steeringTarget: "run",
      steeringOffset: 2,
      content: textContent("hey"),
      receipt: "delivered",
    },
    {
      id: "injected-one",
      from: "assistant",
      turnId: "s1",
      text: "",
      status: "injected",
      parts: [],
    },
    {
      id: "steer-two",
      from: "user",
      turnId: "s2",
      steeringTarget: "run",
      steeringOffset: 2,
      content: textContent("how are you?"),
      receipt: "delivered",
    },
    {
      id: "injected-two",
      from: "assistant",
      turnId: "s2",
      text: "",
      status: "injected",
      parts: [],
    },
  ]
  const result = agentTranscript("chat", steered, [tool])
  expect(result.turns.map((turn) => turn.prompt?.id)).toEqual([
    "user",
    "steer-one",
    "steer-two",
  ])
  expect(result.turns[0]?.toolCalls).toBe(1)
  expect(result.turns[0]?.finalText).toBeNull()
  expect(result.turns[2]?.finalText).toBe("  Done.\n")
  expect(
    result.events.filter((event) => event.payload.type === "turn_completed"),
  ).toHaveLength(1)
  expect(
    result.events.filter((event) => event.payload.type === "user_message"),
  ).toHaveLength(3)
})

it("preserves provider message boundaries, steering positions and exact chunk whitespace", () => {
  const history: Turn[] = [
    turns[0]!,
    {
      id: "response",
      from: "assistant",
      turnId: "run",
      text: "",
      status: "completed",
      parts: [
        {
          offset: 0,
          kind: "text",
          messageId: "before",
          text: "Before ",
          toolId: "",
          noticeId: "",
        },
        {
          offset: 1,
          kind: "text",
          messageId: "before",
          text: "approval.\n",
          toolId: "",
          noticeId: "",
        },
        { offset: 2, kind: "tool", text: "", toolId: "shell", noticeId: "" },
        {
          offset: 4,
          kind: "text",
          messageId: "desktop",
          text: "Desktop answer.",
          toolId: "",
          noticeId: "",
        },
        {
          offset: 5,
          kind: "text",
          messageId: "greeting",
          text: "  I'm ",
          toolId: "",
          noticeId: "",
        },
        {
          offset: 6,
          kind: "text",
          messageId: "greeting",
          text: "well.\n",
          toolId: "",
          noticeId: "",
        },
      ],
    },
    {
      id: "steer",
      from: "user",
      turnId: "s",
      steeringTarget: "run",
      steeringOffset: 3,
      receipt: "delivered",
      content: textContent("How are you?"),
    },
  ]
  const result = agentTranscript("chat", history, [tool])
  expect(result.turns.map((turn) => turn.prompt?.id)).toEqual(["user", "steer"])
  expect(result.turns.map((turn) => turn.finalText)).toEqual([
    "Before approval.\n",
    "  I'm well.\n",
  ])
  expect(
    result.events
      .filter((event) => event.payload.type === "assistant_text")
      .map((event) => event.payload),
  ).toEqual([
    {
      type: "assistant_text",
      text: "Before approval.\n",
      block: { messageId: "before", index: 0 },
    },
    {
      type: "assistant_text",
      text: "Desktop answer.",
      block: { messageId: "desktop", index: 4 },
    },
    {
      type: "assistant_text",
      text: "  I'm well.\n",
      block: { messageId: "greeting", index: 5 },
    },
  ])
  expect(agentTranscript("chat", structuredClone(history), [tool]).events).toEqual(
    result.events,
  )
})
it("carries an MCP tool's structured result beside its text, and none where it has none", () => {
  const result = (extra: Partial<typeof tool>) =>
    [
      ...agentTranscript("chat", turns, [{ ...tool, ...extra }]).resultByCallId.values(),
    ][0]
  expect(
    result({
      mcp: { server: "charts", tool: "show" },
      structuredContent: '{"rows":[1,2]}',
    }),
  ).toMatchObject({ text: tool.details, structured: { rows: [1, 2] } })
  expect(result({})?.structured).toBeNull()
  expect(result({ structuredContent: "not json" })).toMatchObject({
    text: tool.details,
    structured: null,
  })
})

it("merges text across an omitted tool only when messageId is defined", () => {
  const withDefined: typeof turns = [
    {
      id: "turn-defined",
      from: "assistant",
      turnId: "exec-1",
      text: "First second.",
      parts: [
        {
          offset: 0,
          kind: "text",
          messageId: "m1",
          text: "First ",
          toolId: "",
          noticeId: "",
        },
        { offset: 1, kind: "tool", text: "", toolId: "omitted", noticeId: "" },
        {
          offset: 2,
          kind: "text",
          messageId: "m1",
          text: "second.",
          toolId: "",
          noticeId: "",
        },
      ],
    },
  ]
  const definedTexts = agentTranscript("chat", withDefined, [])
    .events.filter((event) => event.payload.type === "assistant_text")
    .map((event) => event.payload)
  expect(definedTexts).toEqual([
    {
      type: "assistant_text",
      text: "First second.",
      block: { messageId: "m1", index: 0 },
    },
  ])

  const withUndefined: typeof turns = [
    {
      id: "turn-undef",
      from: "assistant",
      turnId: "exec-2",
      text: "First second.",
      parts: [
        { offset: 0, kind: "text", text: "First ", toolId: "", noticeId: "" },
        { offset: 1, kind: "tool", text: "", toolId: "omitted", noticeId: "" },
        { offset: 2, kind: "text", text: "second.", toolId: "", noticeId: "" },
      ],
    },
  ]
  const undefTexts = agentTranscript("chat", withUndefined, [])
    .events.filter((event) => event.payload.type === "assistant_text")
    .map((event) => event.payload)
  expect(undefTexts).toEqual([
    { type: "assistant_text", text: "First ", block: null },
    { type: "assistant_text", text: "second.", block: null },
  ])
})

it("handles 200+ turns with tools and steering inputs accurately", () => {
  const count = 220
  const largeTurns: Turn[] = []
  const largeTools: ConversationView["tools"] = []
  for (let i = 0; i < count; i++) {
    const executionId = `exec-${i}`
    largeTurns.push(
      {
        id: `user-${i}`,
        from: "user",
        turnId: executionId,
        content: textContent(`Question ${i}`),
        receipt: "delivered",
      },
      {
        id: `assistant-${i}`,
        from: "assistant",
        turnId: executionId,
        text: `Answer ${i}`,
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: `Thinking ${i}`, toolId: "", noticeId: "" },
          { offset: 1, kind: "tool", text: "", toolId: `tool-${i}`, noticeId: "" },
          { offset: 2, kind: "text", text: `Answer ${i}`, toolId: "", noticeId: "" },
        ],
      },
    )
    largeTools.push({
      turnId: executionId,
      toolId: `tool-${i}`,
      title: `Tool ${i}`,
      kind: "execute",
      status: "completed",
      input: JSON.stringify({ index: i }),
      details: `Result ${i}`,
    })
    if (i % 50 === 0) {
      largeTurns.push({
        id: `steer-${i}`,
        from: "user",
        turnId: `steer-exec-${i}`,
        steeringTarget: executionId,
        steeringOffset: 1,
        content: textContent(`Steer ${i}`),
        receipt: "delivered",
      })
    }
  }
  const transcript = agentTranscript("large-chat", largeTurns, largeTools)
  const steeredCount = Math.ceil(count / 50)
  expect(transcript.turns).toHaveLength(count + steeredCount)
  expect(transcript.resultByCallId.size).toBe(count)
  expect(transcript.turns[0]?.prompt?.id).toBe("user-0")
  expect(transcript.turns[1]?.prompt?.id).toBe("steer-0")
  expect(transcript.turns[1]?.finalText).toBe("Answer 0")
  expect(transcript.turns.at(-1)?.prompt?.id).toBe(`user-${count - 1}`)
  expect(transcript.turns.at(-1)?.finalText).toBe(`Answer ${count - 1}`)
})

it("[UIPERF-004|unit|streaming-reuses-historical-tool-parse] reuses parsed historical tool payloads across streaming chunks and updates when tool payloads change", () => {
  const historicalTool: ConversationView["tools"][number] = {
    turnId: "run-1",
    toolId: "tool-1",
    title: "Read",
    kind: "read",
    status: "completed",
    input: JSON.stringify({ path: "src/index.ts" }),
    details: "ok",
    structuredContent: JSON.stringify({ lines: 42 }),
  }
  const historicalTurns: Turn[] = [
    {
      id: "u1",
      from: "user",
      turnId: "run-1",
      content: textContent("Inspect"),
      receipt: "delivered",
    },
    {
      id: "a1",
      from: "assistant",
      turnId: "run-1",
      text: "Done.",
      parts: [
        { offset: 0, kind: "tool", text: "", toolId: "tool-1", noticeId: "" },
        { offset: 1, kind: "text", text: "Done.", toolId: "", noticeId: "" },
      ],
      status: "completed",
    },
    {
      id: "u2",
      from: "user",
      turnId: "run-2",
      content: textContent("Explain"),
      receipt: "delivered",
    },
  ]

  const parseSpy = vi.spyOn(JSON, "parse")
  try {
    for (let chunk = 1; chunk <= 5; chunk += 1) {
      const streaming: Turn = {
        id: "a2",
        from: "assistant",
        turnId: "run-2",
        text: "word ".repeat(chunk),
        parts: [
          {
            offset: 0,
            kind: "text",
            text: "word ".repeat(chunk),
            toolId: "",
            noticeId: "",
          },
        ],
        status: "running",
      }
      const snapshot = agentTranscript(
        "stream-chat",
        [...historicalTurns, streaming],
        [historicalTool],
      )
      expect(snapshot.turns).toHaveLength(2)
      expect(snapshot.turns[0]?.toolCalls).toBe(1)
    }

    expect(parseSpy).toHaveBeenCalledTimes(2)

    const updatedTool: ConversationView["tools"][number] = {
      ...historicalTool,
      input: JSON.stringify({ path: "src/updated.ts" }),
    }
    const afterUpdate = agentTranscript("stream-chat", historicalTurns, [updatedTool])
    expect(afterUpdate.events[1]?.payload).toMatchObject({
      input: { path: "src/updated.ts" },
    })
  } finally {
    parseSpy.mockRestore()
  }
})

it("populates usage, durationMs, numTurns, and permissionDenials on turn_completed when projected", () => {
  const deniedTool: ConversationView["tools"][number] = {
    turnId: "run-usage",
    toolId: "call-rm",
    title: "bash",
    kind: "execute",
    status: "failed",
    input: JSON.stringify({ command: "rm -rf /tmp/x" }),
    details: "Denied by person",
  }
  const withUsage: Turn[] = [
    {
      id: "u-usage",
      from: "user",
      turnId: "run-usage",
      content: textContent("Clean up"),
      receipt: "delivered",
    },
    {
      id: "a-usage",
      from: "assistant",
      turnId: "run-usage",
      text: "Stopped after refusal.",
      parts: [
        { offset: 0, kind: "tool", text: "", toolId: "call-rm", noticeId: "" },
        {
          offset: 1,
          kind: "text",
          text: "Stopped after refusal.",
          toolId: "",
          noticeId: "",
        },
      ],
      submittedAtMs: 1_000,
      startedAtMs: 1_200,
      endedAtMs: 4_700,
      permissionDenials: 1,
      usage: {
        inputTokens: 12_000,
        outputTokens: 800,
        reasoningTokens: 200,
        cacheReadTokens: 30_000,
        costAmount: "0.0425",
        costCurrency: "USD",
      },
      status: "completed",
    },
  ]

  const transcript = agentTranscript("usage-chat", withUsage, [deniedTool])
  const completed = transcript.events.find(
    (event) => event.payload.type === "turn_completed",
  )
  expect(completed?.payload).toEqual({
    type: "turn_completed",
    status: "completed",
    stopReason: "completed",
    terminalReason: "completed",
    finalText: "Stopped after refusal.",
    usage: {
      totalTokens: 43_000,
      inputTokens: 12_000,
      outputTokens: 800,
      cacheReadTokens: 30_000,
      cacheCreationTokens: null,
      reasoningTokens: 200,
      totalCostUsd: 0.0425,
    },
    durationMs: 3_500,
    numTurns: 1,
    permissionDenials: [
      {
        toolName: "bash",
        callId: "call-rm",
        input: { command: "rm -rf /tmp/x" },
      },
    ],
  })
})
