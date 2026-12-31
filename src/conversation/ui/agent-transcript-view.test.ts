import type { JsonValue } from "@nessalabs/agent-stream"
import { expect, it } from "vitest"
import { agentTranscript } from "../adapters/agent-stream/transcript"
import { textContent } from "../model"
import { agentTurnView } from "./agent-transcript-view"

type RawMutation = (raw: Record<string, JsonValue>) => JsonValue
type Part = ReturnType<typeof agentTurnView>["content"][number]

function items(part: Part | undefined) {
  return (part?.work ?? []).map((step) =>
    step.tool
      ? { key: step.key, kind: "tool" as const, tool: step.tool }
      : step.thought !== undefined
        ? { key: step.key, kind: "thought" as const, text: step.thought }
        : { key: step.key, kind: "text" as const, text: step.text ?? "" },
  )
}

function nullableMetadataTranscript() {
  const transcript = agentTranscript(
    "local",
    [
      {
        id: "local-assistant",
        from: "assistant",
        text: "",
        parts: [
          {
            offset: 0,
            kind: "thought",
            text: "First",
            messageId: "one",
            toolId: "",
            noticeId: "",
          },
          {
            offset: 1,
            kind: "thought",
            text: " second",
            messageId: "two",
            toolId: "",
            noticeId: "",
          },
        ],
      },
    ],
    [],
  )
  const events = transcript.events.filter((event) => event.payload.type === "reasoning")
  expect(events).toHaveLength(2)
  return { transcript, events }
}

function mutateSecondMetadata(mutate: RawMutation) {
  const fixture = nullableMetadataTranscript()
  const second = fixture.events[1]!
  if (second.raw === null || Array.isArray(second.raw) || typeof second.raw !== "object")
    throw new Error("Fixture has no execution metadata")
  Object.defineProperty(second, "raw", { value: mutate(second.raw) })
  return fixture.transcript
}

it("leaves only the extracted answer outside the turn's one working segment", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "user",
        from: "user",
        turnId: "run",
        receipt: "delivered",
        content: textContent("Check"),
      },
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "",
        status: "running",
        parts: [
          {
            offset: 0,
            kind: "text",
            text: "Checking.",
            messageId: "a",
            toolId: "",
            noticeId: "",
          },
          { offset: 1, kind: "tool", text: "", toolId: "tool", noticeId: "" },
        ],
      },
      {
        id: "steer",
        from: "user",
        turnId: "s",
        receipt: "delivered",
        content: textContent("Wait"),
        steeringTarget: "run",
        steeringOffset: 2,
      },
    ],
    [
      {
        turnId: "run",
        toolId: "tool",
        title: "Shell",
        kind: "execute",
        input: "{}",
        details: "",
        status: "pending",
      },
    ],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(
    row.content.map((part) =>
      "text" in part
        ? part.text
        : "notice" in part
          ? part.notice
          : items(part).map((item) => item.kind),
    ),
  ).toEqual([["tool"], "Checking."])
  const activity = row.content.find((part) => "work" in part)
  expect(activity && "work" in activity ? items(activity)[0] : undefined).toMatchObject({
    kind: "tool",
    tool: { title: "Shell", status: "pending" },
  })
})

it.each(["pending", "running", "completed", "failed"])(
  "settles a cancelled execution with a %s tool without overwriting actual results",
  (status) => {
    const transcript = agentTranscript(
      "chat",
      [
        {
          id: "assistant",
          from: "assistant",
          turnId: "run",
          text: "",
          status: "cancelled",
          parts: [{ offset: 0, kind: "tool", text: "", toolId: "tool", noticeId: "" }],
        },
      ],
      [
        {
          turnId: "run",
          toolId: "tool",
          title: "Shell",
          kind: "execute",
          input: "{}",
          details: "",
          status,
        },
      ],
    )
    const row = agentTurnView(transcript.turns[0]!, transcript)
    const activity = row.content.find((part) => "work" in part)
    const item = activity && "work" in activity ? items(activity)[0] : undefined
    expect(item?.kind === "tool" ? item.tool.status : undefined).toBe(
      status === "completed" || status === "failed" ? status : "stopped",
    )
  },
)

it.each([
  ["running", true, false],
  ["completed", false, true],
  ["cancelled", false, true],
  ["failed", false, true],
] as const)(
  "keeps a pre-steering activity tied to its %s execution",
  (status, running, terminal) => {
    const transcript = agentTranscript(
      "chat",
      [
        {
          id: "user",
          from: "user",
          turnId: "run",
          receipt: "delivered",
          content: textContent("Inspect"),
        },
        {
          id: "assistant",
          from: "assistant",
          turnId: "run",
          text: "Done",
          status,
          parts: [
            { offset: 0, kind: "tool", text: "", toolId: "tool", noticeId: "" },
            { offset: 2, kind: "text", text: "Done", toolId: "", noticeId: "" },
          ],
        },
        {
          id: "steer",
          from: "user",
          turnId: "steer-run",
          receipt: "delivered",
          content: textContent("Also inspect this"),
          steeringTarget: "run",
          steeringOffset: 1,
        },
      ],
      [
        {
          turnId: "run",
          toolId: "tool",
          title: "Shell",
          kind: "execute",
          input: "{}",
          details: "done",
          status: "completed",
        },
      ],
    )

    expect(transcript.turns).toHaveLength(2)
    expect(transcript.turns[0]?.completed).toBeNull()
    expect(Boolean(transcript.turns[1]?.completed)).toBe(terminal)
    const first = agentTurnView(transcript.turns[0]!, transcript)
    const activity = first.content.find((part) => "work" in part)
    expect(activity && "work" in activity ? activity.running : undefined).toBe(running)
  },
)

it("settles a thought-only activity from its source execution across steering", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "user",
        from: "user",
        turnId: "run",
        receipt: "delivered",
        content: textContent("Think"),
      },
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done",
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: "Considering", toolId: "", noticeId: "" },
          { offset: 2, kind: "text", text: "Done", toolId: "", noticeId: "" },
        ],
      },
      {
        id: "steer",
        from: "user",
        turnId: "steer-run",
        receipt: "delivered",
        content: textContent("One more thing"),
        steeringTarget: "run",
        steeringOffset: 1,
      },
    ],
    [],
  )

  const first = agentTurnView(transcript.turns[0]!, transcript)
  const activity = first.content.find((part) => "work" in part)
  expect(activity).toMatchObject({
    work: [{ thought: "Considering" }],
    running: false,
  })
  expect(transcript.turns[0]?.completed).toBeNull()
  expect(transcript.turns[1]?.completed?.payload.type).toBe("turn_completed")
})

it("uses the source turn identity when a local assistant has no execution id", () => {
  const transcript = agentTranscript(
    "local",
    [
      {
        id: "local-assistant",
        from: "assistant",
        text: "",
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: "Local thought", toolId: "", noticeId: "" },
        ],
      },
    ],
    [],
  )

  expect(transcript.events[0]?.raw).toMatchObject({
    sourceTurnId: "local-assistant",
    executionId: null,
    executionStatus: "completed",
    activityRunning: false,
  })
  const activity = agentTurnView(transcript.turns[0]!, transcript).content[0]
  expect(activity && "work" in activity ? activity.running : undefined).toBe(false)
})

it("accepts agreeing source rows with nullable execution identity and status", () => {
  const { transcript } = nullableMetadataTranscript()
  expect(transcript.events[0]?.raw).toMatchObject({
    sourceTurnId: "local-assistant",
    executionId: null,
    executionStatus: null,
    activityRunning: true,
  })
  const activity = agentTurnView(transcript.turns[0]!, transcript).content[0]
  expect(activity).toMatchObject({
    work: [{ thought: "First second" }],
    running: true,
  })
})

it.each([
  ["source turn", (raw) => ({ ...raw, sourceTurnId: "another-turn" })],
  ["execution id", (raw) => ({ ...raw, executionId: "run" })],
  ["execution status", (raw) => ({ ...raw, executionStatus: "completed" })],
  ["running state", (raw) => ({ ...raw, activityRunning: false })],
] satisfies readonly [string, RawMutation][])(
  "rejects one row that contradicts its source %s",
  (_field, mutate) => {
    const transcript = mutateSecondMetadata(mutate)
    expect(() => agentTurnView(transcript.turns[0]!, transcript)).toThrow(
      "Transcript row combines different execution metadata",
    )
  },
)

it.each([
  ["missing metadata", () => null, "missing"],
  ["source turn", (raw) => ({ ...raw, sourceTurnId: 7 }), "missing"],
  ["execution id", (raw) => ({ ...raw, executionId: false }), "invalid"],
  ["execution status", (raw) => ({ ...raw, executionStatus: [] }), "invalid"],
  ["running state", (raw) => ({ ...raw, activityRunning: "yes" }), "missing"],
] satisfies readonly [string, RawMutation, string][])(
  "rejects a row with %s instead of typed source metadata",
  (_field, mutate, reason) => {
    const transcript = mutateSecondMetadata(mutate)
    expect(() => agentTurnView(transcript.turns[0]!, transcript)).toThrow(reason)
  },
)

it("rejects disagreement between an activity event and its terminal event", () => {
  const transcript = agentTranscript(
    "local",
    [
      {
        id: "local-assistant",
        from: "assistant",
        text: "",
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: "Finished", toolId: "", noticeId: "" },
        ],
      },
    ],
    [],
  )
  const turn = transcript.turns[0]!
  const terminal = turn.completed
  expect(terminal?.payload.type).toBe("turn_completed")
  if (
    !terminal ||
    terminal.raw === null ||
    Array.isArray(terminal.raw) ||
    typeof terminal.raw !== "object"
  )
    throw new Error("Fixture terminal has no execution metadata")
  Object.defineProperty(terminal, "raw", {
    value: { ...terminal.raw, sourceTurnId: "another-turn" },
  })

  expect(() => agentTurnView(turn, transcript)).toThrow(
    "Transcript row combines different execution metadata",
  )
})

it("keeps streamed whitespace inside a thought and omits a whole whitespace-only run", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done",
        status: "completed",
        parts: [
          {
            offset: 0,
            kind: "thought",
            text: "hello",
            messageId: "thought",
            toolId: "",
            noticeId: "",
          },
          {
            offset: 1,
            kind: "thought",
            text: " ",
            messageId: "space",
            toolId: "",
            noticeId: "",
          },
          {
            offset: 2,
            kind: "thought",
            text: "world",
            messageId: "world",
            toolId: "",
            noticeId: "",
          },
          { offset: 3, kind: "tool", text: "", toolId: "tool", noticeId: "" },
          {
            offset: 4,
            kind: "thought",
            text: "\n\n",
            messageId: "empty",
            toolId: "",
            noticeId: "",
          },
          {
            offset: 5,
            kind: "text",
            text: "Done",
            messageId: "answer",
            toolId: "",
            noticeId: "",
          },
        ],
      },
    ],
    [
      {
        turnId: "run",
        toolId: "tool",
        title: "Shell",
        kind: "execute",
        input: "{}",
        details: "done",
        status: "completed",
      },
    ],
  )
  expect(
    transcript.events
      .filter((event) => event.payload.type === "reasoning")
      .map((event) =>
        event.payload.type === "reasoning" ? event.payload.text : "unreachable",
      ),
  ).toEqual(["hello", " ", "world", "\n\n"])
  const row = agentTurnView(transcript.turns[0]!, transcript)
  const activities = row.content.filter((part) => "work" in part)
  expect(activities).toHaveLength(1)
  expect(activities[0] && "work" in activities[0] ? items(activities[0]) : []).toEqual([
    { key: "assistant:0", kind: "thought", text: "hello world" },
    {
      key: '["run","tool"]:start',
      kind: "tool",
      tool: expect.objectContaining({ title: "Shell" }),
    },
  ])
})

it("projects alternating thoughts and tools into one ordered turn activity", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done",
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: "First", toolId: "", noticeId: "" },
          { offset: 1, kind: "tool", text: "", toolId: "one", noticeId: "" },
          { offset: 2, kind: "thought", text: "Second", toolId: "", noticeId: "" },
          { offset: 3, kind: "tool", text: "", toolId: "two", noticeId: "" },
          { offset: 4, kind: "text", text: "Done", toolId: "", noticeId: "" },
        ],
      },
    ],
    [
      {
        turnId: "run",
        toolId: "one",
        title: "One",
        kind: "execute",
        input: "",
        details: "first result",
        status: "failed",
      },
      {
        turnId: "run",
        toolId: "two",
        title: "Two",
        kind: "execute",
        input: "",
        details: "second result",
        status: "completed",
      },
    ],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  const activities = row.content.filter((part) => "work" in part)
  expect(activities).toHaveLength(1)
  expect(
    activities[0] && "work" in activities[0]
      ? items(activities[0]).map((item) =>
          item.kind === "tool" ? `${item.tool.title}:${item.tool.status}` : item.text,
        )
      : [],
  ).toEqual(["First", "One:failed", "Second", "Two:completed"])
})

it("keeps a row for a turn of images alone, so the transcript has a user turn to paint", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "pictures",
        from: "user",
        turnId: "run",
        receipt: "delivered",
        content: [
          {
            type: "image-reference",
            digest: `sha256:${"ab".repeat(32)}`,
            mediaType: "image/png",
            size: 2048,
          },
        ],
      },
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "A finder window.",
        status: "completed",
        parts: [
          { offset: 0, kind: "text", text: "A finder window.", toolId: "", noticeId: "" },
        ],
      },
    ],
    [],
  )
  const rows = transcript.turns.map((turn) => agentTurnView(turn, transcript))
  expect(rows.map((row) => row.promptId)).toEqual(["pictures"])
})

it("gathers a turn's thinking and tools into one segment, dropping empty thoughts", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done.",
        status: "completed",
        parts: [
          { offset: 0, kind: "thought", text: "Looking.", toolId: "", noticeId: "" },
          { offset: 1, kind: "tool", text: "", toolId: "one", noticeId: "" },
          { offset: 2, kind: "thought", text: "\n\n", toolId: "", noticeId: "" },
          { offset: 3, kind: "thought", text: "Wrong name.", toolId: "", noticeId: "" },
          { offset: 4, kind: "tool", text: "", toolId: "two", noticeId: "" },
          { offset: 5, kind: "text", text: "Done.", toolId: "", noticeId: "" },
        ],
      },
    ],
    ["one", "two"].map((toolId) => ({
      turnId: "run",
      toolId,
      title: "Shell",
      kind: "execute",
      input: "{}",
      details: "",
      status: "completed",
    })),
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(row.content.map((part) => part.text ?? part.work?.length)).toEqual([4, "Done."])
  expect(row.content[0]?.work?.map((step) => step.thought ?? step.tool?.title)).toEqual([
    "Looking.",
    "Shell",
    "Wrong name.",
    "Shell",
  ])
})

it("keeps a failed tool in the expansion, where somebody can go looking for it", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "I could not read it.",
        status: "completed",
        parts: [
          { offset: 0, kind: "tool", text: "", toolId: "tool", noticeId: "" },
          {
            offset: 1,
            kind: "text",
            text: "I could not read it.",
            toolId: "",
            noticeId: "",
          },
        ],
      },
    ],
    [
      {
        turnId: "run",
        toolId: "tool",
        title: "Read",
        kind: "execute",
        input: "{}",
        details: "No such file",
        status: "failed",
      },
    ],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  const [step] = row.content[0]?.work ?? []
  expect(step?.tool?.status).toBe("failed")
  expect(step?.tool?.details).toBe("No such file")
})

it("keeps what the agent said on the way apart from what it thought", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "All set.",
        status: "completed",
        parts: [
          { offset: 0, kind: "text", text: "Let me check.", toolId: "", noticeId: "" },
          {
            offset: 1,
            kind: "thought",
            text: "The config moved.",
            toolId: "",
            noticeId: "",
          },
          { offset: 2, kind: "text", text: "All set.", toolId: "", noticeId: "" },
        ],
      },
    ],
    [],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(row.content[0]?.work).toEqual([
    { key: expect.any(String), text: "Let me check." },
    { key: expect.any(String), thought: "The config moved." },
  ])
  expect(row.content[1]?.text).toBe("All set.")
})

it("keys the answer on the turn, so the bubble is not remounted as the turn goes on", () => {
  const view = (
    text: string,
    parts: {
      offset: number
      kind: "text"
      text: string
      toolId: string
      noticeId: string
    }[],
  ) => {
    const transcript = agentTranscript(
      "chat",
      [
        {
          id: "assistant",
          from: "assistant",
          turnId: "run",
          text,
          status: "running",
          parts,
        },
      ],
      [],
    )
    const row = agentTurnView(transcript.turns[0]!, transcript)
    return row.content.find((part) => part.text !== undefined)?.key
  }
  const said = {
    offset: 0,
    kind: "text" as const,
    text: "Working on it.",
    toolId: "",
    noticeId: "",
  }
  expect(view("Working on it.", [said])).toBe(
    view("Here it is.", [said, { ...said, offset: 1, text: "Here it is." }]),
  )
})

it("keeps interim Markdown exactly as written, boundary whitespace included", () => {
  const said = "    const x = 1\nline one  \n"
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done.",
        status: "completed",
        parts: [
          {
            offset: 0,
            kind: "text",
            text: said,
            messageId: "said",
            toolId: "",
            noticeId: "",
          },
          {
            offset: 1,
            kind: "text",
            text: "Done.",
            messageId: "answer",
            toolId: "",
            noticeId: "",
          },
        ],
      },
    ],
    [],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(row.content[0]?.work).toEqual([{ key: expect.any(String), text: said }])
})

it("splits work around distinct local notices without changing their meaning", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "Done",
        status: "completed",
        parts: [
          {
            offset: 0,
            kind: "thought",
            text: "Before",
            toolId: "",
            noticeId: "",
          },
          { offset: 1, kind: "tool", text: "", toolId: "one", noticeId: "" },
          {
            offset: 2,
            kind: "local_notice",
            text: "Nessa declined the review.",
            toolId: "",
            noticeId: "1",
          },
          {
            offset: 3,
            kind: "thought",
            text: "After",
            toolId: "",
            noticeId: "",
          },
          { offset: 4, kind: "tool", text: "", toolId: "two", noticeId: "" },
          {
            offset: 5,
            kind: "local_notice",
            text: "Nessa declined the review.",
            toolId: "",
            noticeId: "2",
          },
          { offset: 6, kind: "text", text: "Done", toolId: "", noticeId: "" },
        ],
      },
    ],
    ["one", "two"].map((toolId) => ({
      turnId: "run",
      toolId,
      title: toolId === "one" ? "Read" : "Shell",
      kind: "execute",
      input: "{}",
      details: "done",
      status: "completed",
    })),
  )

  expect(
    transcript.events
      .filter(({ payload }) =>
        ["reasoning", "tool_call_started", "unknown"].includes(payload.type),
      )
      .map(({ payload }) => payload.type),
  ).toEqual([
    "reasoning",
    "tool_call_started",
    "unknown",
    "reasoning",
    "tool_call_started",
    "unknown",
  ])
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(
    row.content.map((part) =>
      "notice" in part
        ? { notice: part.notice, key: part.key }
        : "work" in part
          ? items(part).map((item) =>
              item.kind === "tool" ? item.tool.title : item.text,
            )
          : part.text,
    ),
  ).toEqual([
    ["Before", "Read"],
    { notice: "Nessa declined the review.", key: "notice:1" },
    ["After", "Shell"],
    { notice: "Nessa declined the review.", key: "notice:2" },
    "Done",
  ])
  expect(
    transcript.events.filter((event) => event.payload.type === "permission_denied"),
  ).toEqual([])
})

it("shows a hook notice beside a review notice that uses the same decimal", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "",
        status: "cancelled",
        parts: [
          {
            offset: 0,
            kind: "local_notice",
            text: "Nessa declined a tool review labeled Bash because that tool is not reviewable here.",
            toolId: "",
            noticeId: "7",
            noticeKind: "review",
          },
          {
            offset: 1,
            kind: "local_notice",
            text: "Nessa stopped this turn before write_file ran because a hook refused it: shell is blocked.",
            toolId: "",
            noticeId: "7",
            noticeKind: "hook",
          },
        ],
      },
    ],
    [],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(
    row.content.map((part) =>
      "notice" in part ? { notice: part.notice, key: part.key } : part,
    ),
  ).toEqual([
    {
      notice:
        "Nessa declined a tool review labeled Bash because that tool is not reviewable here.",
      key: "notice:7",
    },
    {
      notice:
        "Nessa stopped this turn before write_file ran because a hook refused it: shell is blocked.",
      key: "notice:hook:7",
    },
  ])
})

it("shows a deadline notice beside a review notice that uses the same decimal", () => {
  const transcript = agentTranscript(
    "chat",
    [
      {
        id: "assistant",
        from: "assistant",
        turnId: "run",
        text: "",
        status: "completed",
        parts: [
          {
            offset: 0,
            kind: "local_notice",
            text: "Denied automatically: the review waited too long.",
            toolId: "",
            noticeId: "7",
            noticeKind: "deadline",
          },
          {
            offset: 1,
            kind: "local_notice",
            text: "Nessa declined a tool review labeled Bash because that tool is not reviewable here.",
            toolId: "",
            noticeId: "7",
            noticeKind: "review",
          },
        ],
      },
    ],
    [],
  )
  const row = agentTurnView(transcript.turns[0]!, transcript)
  expect(
    row.content.map((part) =>
      "notice" in part ? { notice: part.notice, key: part.key } : part,
    ),
  ).toEqual([
    {
      notice: "Denied automatically: the review waited too long.",
      key: "notice:deadline:7",
    },
    {
      notice:
        "Nessa declined a tool review labeled Bash because that tool is not reviewable here.",
      key: "notice:7",
    },
  ])
})

it("projects 200+ turns identically with explicit turnIndex and default lookup", () => {
  const count = 220
  const turns = Array.from({ length: count }, (_, i) => [
    {
      id: `user-${i}`,
      from: "user" as const,
      executionId: `exec-${i}`,
      receipt: "delivered" as const,
      content: textContent(`Prompt ${i}`),
    },
    {
      id: `assistant-${i}`,
      from: "assistant" as const,
      executionId: `exec-${i}`,
      text: `Answer ${i}`,
      status: "completed",
      parts: [
        {
          offset: 0,
          kind: "thought" as const,
          text: `Thought ${i}`,
          toolId: "",
          noticeId: "",
        },
        { offset: 1, kind: "tool" as const, text: "", toolId: `tool-${i}`, noticeId: "" },
        {
          offset: 2,
          kind: "text" as const,
          text: `Interim ${i}`,
          messageId: `m-${i}-a`,
          toolId: "",
          noticeId: "",
        },
        {
          offset: 3,
          kind: "text" as const,
          text: `Answer ${i}`,
          messageId: `m-${i}-b`,
          toolId: "",
          noticeId: "",
        },
      ],
    },
  ]).flat()
  const tools = Array.from({ length: count }, (_, i) => ({
    turnId: `exec-${i}`,
    toolId: `tool-${i}`,
    title: `Shell ${i}`,
    kind: "execute",
    input: "{}",
    details: `output-${i}`,
    status: "completed",
  }))
  const transcript = agentTranscript("large", turns, tools)
  const indexed = transcript.turns.map((turn, index) =>
    agentTurnView(turn, transcript, index),
  )
  expect(indexed).toHaveLength(count)
  expect(indexed[0]?.promptId).toBe("user-0")
  expect(indexed[0]?.content.at(-1)?.text).toBe("Answer 0")
  expect(indexed[count - 1]?.promptId).toBe(`user-${count - 1}`)
  expect(indexed[count - 1]?.content.at(-1)?.text).toBe(`Answer ${count - 1}`)
  expect(indexed[0]).toEqual(agentTurnView(transcript.turns[0]!, transcript))
  expect(indexed[100]).toEqual(agentTurnView(transcript.turns[100]!, transcript))
  expect(indexed[count - 1]).toEqual(
    agentTurnView(transcript.turns[count - 1]!, transcript),
  )
})

it("names a step by its reason and lists a marker's words there (PANELWORK-001, PANELWORK-003)", () => {
  const part = (kind: "text" | "thought" | "tool", text: string, toolId = "") => ({
    offset: 0,
    kind,
    text,
    toolId,
    noticeId: "",
  })
  const call = (toolId: string, title: string, input: object) => ({
    turnId: "run",
    toolId,
    title,
    kind: "other",
    status: "completed",
    input: JSON.stringify(input),
    details: "ok",
  })
  const command = "curl -fsSL https://vancouver.ca"
  const transcript = agentTranscript(
    "chat",
    [
      { id: "ask", from: "user", content: textContent("fines?"), receipt: "delivered" },
      {
        id: "answer",
        from: "assistant",
        text: "",
        turnId: "run",
        status: "completed",
        parts: [
          { ...part("text", '::browser-complete{title="Checked browser availability"}') },
          { ...part("tool", "", "shell"), offset: 1 },
          { ...part("tool", "", "read"), offset: 2 },
          { ...part("text", "Usually a ticket."), offset: 3 },
        ],
      },
    ],
    [
      call("shell", "mcp.nessa.shell", {
        server: "nessa",
        tool: "shell",
        arguments: { command, reason: "Search official fines" },
      }),
      call("read", "mcp.nessa-agents.read_turn", {
        server: "a",
        tool: "b",
        arguments: {},
      }),
    ],
  )
  const { content } = agentTurnView(transcript.turns[0]!, transcript)
  expect(content.map(({ text }) => text)).toEqual([undefined, "Usually a ticket."])
  const [note, shell, read] = content[0]?.work ?? []
  expect(note?.thought).toBe("Checked browser availability")
  expect(shell?.tool).toMatchObject({ title: "Search official fines", input: command })
  expect(read?.tool).toMatchObject({ title: "Read turn" })
})
