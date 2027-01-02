import { offersAuthenticationRecovery } from "../../../../provider-authentication/model/recovery"
import {
  deadlinePendingLine,
  type SessionMessage,
  type SessionPermission,
  type SessionView,
  type SessionTool,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { appWidget } from "../../../widgets/app/model/app-ref"
import { fixtureListing } from "../in-memory/fixture-catalog"
import { messageText, shownWhole, type TurnMessage } from "../../model/transcript"
import { waitingDecisions } from "../../model/waiting-decisions"
import {
  approvalId,
  askFrom,
  handoffId,
  modelFor,
  noteId,
  publishedAfterId,
  unreadableId,
  unreadableOverflowId,
  publishedBeforeId,
  reviewOf,
  runningModel,
  sameSummary,
  summaryFrom,
  transcriptFrom,
} from "./gateway-views"
import { inputId, replyId } from "../../model/message-turn"
import {
  GATEWAY_NOW_MS,
  note,
  questionKey,
  row,
  shownQuestion,
  view,
  type Unkeyed,
} from "./fake-gateway"

const at = () => 42

function signInRuntime(agent: string) {
  return {
    model: "x",
    provider: "x",
    workspace: "/",
    agent,
    modelName: "x",
    contextWindowTokens: 1,
    reasoning: false,
  }
}

const turn = (change: Partial<SessionMessage> = {}): SessionMessage => ({
  turnId: "e1",
  turn: 0,
  userText: "Chart the sales",
  attachments: [],
  files: [],
  status: "completed",
  parts: [],
  ...change,
})

const tool = (change: Partial<SessionTool> = {}): SessionTool => ({
  turnId: "e1",
  toolId: "t1",
  title: "Draw a chart",
  kind: "other",
  status: "completed",
  details: "",
  input: "",
  nativeHooks: "off",
  ...change,
})

const toolPart = (toolId: string, offset: number) => ({
  offset,
  kind: "tool" as const,
  text: "",
  toolId,
  noticeId: "",
})
const textPart = (text: string, offset: number, messageId?: string) => ({
  offset,
  kind: "text" as const,
  text,
  toolId: "",
  noticeId: "",
  ...(messageId === undefined ? {} : { messageId }),
})

const reviewKey = (index: number) => index.toString(16).padStart(32, "0")
function reviewedTranscript(
  change: Omit<Partial<SessionView>, "permissions"> & {
    permissions: Unkeyed<SessionPermission>[]
  },
  receivedAtMs = GATEWAY_NOW_MS,
) {
  const entries = change.permissions.map((permission, index) => ({
    reviewId: reviewKey(index),
    origin: permission.origin.kind,
    toolName: permission.toolName,
  }))
  return transcriptFrom(
    view("c", { ...change, permissions: entries }),
    1,
    at,
    receivedAtMs,
    change.permissions.map((permission, index) => ({
      state: "loaded" as const,
      entry: entries[index]!,
      shown: { ...permission, reviewId: entries[index]!.reviewId },
    })),
  )
}

describe("what a bounded view says about history it did not draw", () => {
  const states = [
    "not_loaded",
    "partial",
    "complete_empty",
    "complete",
    "stale",
    "unknown",
  ] as const

  it("carries omitted and unconfirmed history, and nothing when the view says it is whole", () => {
    for (const transcriptState of states) {
      for (const truncated of [false, true]) {
        const history = transcriptFrom(
          view("c", { transcriptState, truncated }),
          1,
          at,
          GATEWAY_NOW_MS,
        ).history
        const unconfirmed =
          transcriptState === "not_loaded" ||
          transcriptState === "partial" ||
          transcriptState === "stale" ||
          transcriptState === "unknown"
        if (!truncated && !unconfirmed) expect(history).toBeUndefined()
        else expect(history).toEqual({ omitted: truncated, unconfirmed })
      }
    }
  })

  it("keeps the turns the view did draw when it says older ones were left out", () => {
    const transcript = transcriptFrom(
      view("c", {
        truncated: true,
        transcriptState: "complete",
        messages: [turn({ userText: "recent", parts: [textPart("still here", 0)] })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => message.id)).toEqual([
      inputId("e1"),
      replyId("e1"),
    ])
    expect(transcript.history).toEqual({ omitted: true, unconfirmed: false })
  })
})

describe("a conversation view as a transcript", () => {
  it("[WINASK-007|test|answer-comes-with-the-message] keeps what a message answered", () => {
    const answered = {
      askId: "f".repeat(32),
      question: "Ship it?",
      options: ["Ship", "Hold"],
      picked: 1,
    }
    const transcript = transcriptFrom(
      view("c", { messages: [turn({ userText: "Hold", answered })] }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[0]).toMatchObject({ role: "user", answered })
  })

  it("takes the plan the gateway gives and draws no step for a plan call", () => {
    const plan = {
      version: "e1/p1",
      turnId: "e1",
      steps: [
        { text: "Read the test", status: "done" as const },
        { text: "Write it", status: "skipped" as const, note: "Named already" },
      ],
      running: false,
    }
    const transcript = transcriptFrom(
      view("c", {
        transcriptState: "complete",
        messages: [turn({ parts: [toolPart("p1", 0), toolPart("t1", 1)] })],
        tools: [
          tool({ toolId: "p1", mcp: { server: "nessa-agents", tool: "update_plan" } }),
          tool(),
        ],
        plan,
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.plan).toEqual(plan)
    const reply = transcript.messages.find((message) => message.id === replyId("e1"))
    expect(JSON.stringify(reply)).not.toContain('"p1"')
    expect(JSON.stringify(reply)).toContain('"t1"')
    expect(
      transcriptFrom(
        view("c", { transcriptState: "complete", messages: [turn()] }),
        1,
        at,
        GATEWAY_NOW_MS,
      ).plan,
    ).toBeUndefined()
  })

  it("ends the turn with the card it shows and draws no step for the call (CHATVIEW-007)", () => {
    const views = [
      {
        viewId: "0123456789abcdef0123456789abcdef",
        version: "1.0",
        state: "open" as const,
        kind: "message" as const,
        message: { to: "Mia", text: "Running late." },
        fallback: "A message to Mia is ready.",
      },
    ]
    const drawn = (status: "completed" | "failed", name = "show_view") =>
      transcriptFrom(
        view("a", {
          messages: [
            turn({
              views,
              parts: [{ offset: 0, kind: "tool", text: "", toolId: "v1", noticeId: "" }],
            }),
          ],
          tools: [
            tool({
              toolId: "v1",
              status,
              mcp: { server: "nessa-agents", tool: name },
            }),
          ],
        }),
        1,
        at,
        GATEWAY_NOW_MS,
      ).messages.find((message) => message.role === "agent")
    expect(drawn("completed")).toMatchObject({ parts: [], views })
    expect(drawn("completed", "set_timer")).toMatchObject({ parts: [], views })
    expect(drawn("failed")).toMatchObject({ parts: [{ kind: "step" }], views })
  })

  it("names the attempt whose plan each reply ends with, as its message carries it, and draws no plan call as a step", () => {
    const planCall = (
      toolId: string,
      executionId: string,
      status: SessionTool["status"],
    ) =>
      tool({
        toolId,
        turnId: executionId,
        status,
        mcp: { server: "nessa-agents", tool: "update_plan" },
      })
    const plan = {
      version: "e2/2",
      turnId: "e2",
      steps: [{ text: "Write it", status: "in_progress" as const }],
      running: true,
    }
    const partsFor = (shown: typeof plan | undefined) =>
      transcriptFrom(
        view("c", {
          transcriptState: "complete",
          messages: [
            turn({
              turnId: "e1",
              turn: 0,
              parts: [toolPart("a", 0)],
              ...(shown ? { plan: { ...shown, turnId: "e1", version: "e1/1" } } : {}),
            }),
            turn({
              turnId: "e2",
              turn: 1,
              ...(shown ? { plan: shown } : {}),
              parts: [
                textPart("Starting", 0, "m"),
                toolPart("b", 1),
                toolPart("c", 2),
                toolPart("t1", 3),
                toolPart("d", 4),
              ],
            }),
          ],
          tools: [
            planCall("a", "e1", "completed"),
            planCall("b", "e2", "failed"),
            planCall("c", "e2", "completed"),
            tool({ turnId: "e2" }),
            planCall("d", "e2", "completed"),
          ],
          ...(shown ? { plan: shown } : {}),
        }),
        1,
        at,
        GATEWAY_NOW_MS,
      ).messages.map((message) => [
        message.role === "agent" ? (message.plan ?? null) : null,
        ...message.parts.map((part) => part.kind),
      ])
    const withPlan = partsFor(plan)
    expect(withPlan).toEqual([
      [null, "text"],
      ["e1"],
      [null, "text"],
      ["e2", "text", "step"],
    ])
    expect(partsFor(undefined)).toEqual([
      [null, "text"],
      [null, "text"],
      [null, "text", "step"],
    ])
  })

  it("keeps saying the agent works after a post, and shows nothing of a turn that posted nothing", () => {
    const shown = (postsOnly: true | undefined) =>
      transcriptFrom(
        view("c", {
          ...(postsOnly ? { postsOnly } : {}),
          messages: [
            turn({ turnId: "quiet", userText: "", parts: [], status: "completed" }),
            turn({ turnId: "e2", parts: [textPart("On it.", 0)], status: "running" }),
          ],
        }),
        1,
        at,
        GATEWAY_NOW_MS,
      )
    expect(shown(undefined).activity).toBeNull()
    const posts = shown(true)
    expect(posts.activity?.label).toBe("Thinking")
    expect(posts.messages.map((message) => message.id)).toEqual([
      inputId("e2"),
      replyId("e2"),
    ])
  })

  it("[COMPANION-003|test|listed-in-order] keeps what stands beside a chat in the order the gateway lists it", () => {
    const companions = [
      {
        pluginId: "phones",
        view: "phone",
        at: "udid-1",
        title: "iPhone 17e",
        lends: "everything" as const,
      },
      {
        view: "simulator",
        title: "iPhone Air",
        status: "Running",
        lends: "reading" as const,
      },
    ]
    const shown = (listed: SessionView["companions"]) =>
      transcriptFrom(view("c", { companions: listed }), 1, at, GATEWAY_NOW_MS).companions
    expect(shown(companions)).toEqual([
      {
        appId: "phones",
        view: "phone",
        at: "udid-1",
        title: "iPhone 17e",
        lends: "everything",
      },
      {
        appId: null,
        view: "simulator",
        title: "iPhone Air",
        status: "Running",
        lends: "reading",
      },
    ])
    expect(shown(undefined)).toBeUndefined()
  })

  it("names the step its cloud machine is on instead of Thinking, and puts a finished one on the reply it waited for", () => {
    const S = GATEWAY_NOW_MS
    const running = transcriptFrom(
      view("c", {
        setup: [
          {
            state: "running",
            turnId: "e2",
            steps: [
              { step: "waking", startedAtMs: S - 9_000, endedAtMs: S - 4_000 },
              { step: "connecting", startedAtMs: S - 4_000 },
            ],
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(running.activity).toEqual({
      label: "Connecting",
      since: S - 9_000,
      setup: true,
    })
    const ready = transcriptFrom(
      view("c", {
        messages: [turn({ parts: [textPart("done", 0)] })],
        setup: [
          {
            state: "ready",
            turnId: "e1",
            steps: [{ step: "creating", startedAtMs: S - 30_000, endedAtMs: S - 1_000 }],
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const reply = ready.messages.find((message) => message.id === replyId("e1"))
    expect(
      reply && "setup" in reply ? reply.setup?.steps.map((step) => step.step) : [],
    ).toEqual(["creating"])
    expect(ready.activity ?? null).toBeNull()
  })

  it("keeps an MCP App's widget part after its tool's step, and none for a tool without a UI", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ parts: [toolPart("t1", 0), toolPart("t2", 1)] })],
        tools: [
          tool({
            mcp: { server: "charts", tool: "draw", resourceUri: "ui://charts/draw" },
          }),
          tool({
            toolId: "t2",
            title: "List rows",
            mcp: { server: "charts", tool: "rows" },
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const reply = transcript.messages.find((message) => message.role === "agent")
    expect(reply?.parts).toEqual([
      { kind: "step", step: "run", label: "Draw a chart", id: "t1", status: "completed" },
      { kind: "widget", widget: appWidget("charts", "c", "e1", "t1") },
      { kind: "step", step: "run", label: "List rows", id: "t2", status: "completed" },
    ])
  })

  it("names the input by its execution id, so the window's message is found under the id it sent", () => {
    const sent = "0b6a4f0e-2a1c-4f53-9a55-3f0f1a6d2b7c"
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ turnId: sent, parts: [textPart("Done", 0)] })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => message.id)).toEqual([
      sent,
      replyId(sent),
    ])
  })

  it("[USAGE-007|test|chat-wire] a turn refused at a cost limit ends on the limit, not the error", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Ship it",
            status: "failed",
            error: "budget exhausted",
            budgetExhausted: { scope: "team", period: "month", periodEndMs: 1 },
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const marked = transcript.messages.find(
      (message) => "terminal" in message && message.terminal,
    ) as TurnMessage | undefined
    expect(marked?.terminal).toEqual({
      status: "failed",
      costLimit: { scope: "team", period: "month" },
    })
    const asked = transcript.messages.find(
      (message) => "role" in message && message.role === "user",
    ) as TurnMessage | undefined
    expect(asked?.retry).toBeUndefined()
  })

  it("[USAGE-007|test|chat-wire] a resumed try refused at a cost limit ends on the limit, not on Send again", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Ship it",
            status: "failed",
            error: "Provider overloaded (529).",
          }),
          turn({
            turnId: "r1",
            userText: "Ship it",
            retried: true,
            resumedFrom: "e1",
            resumeAttempt: 1,
            status: "failed",
            error: "budget exhausted",
            budgetExhausted: { scope: "team", period: "day", periodEndMs: 1 },
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const messages = transcript.messages as TurnMessage[]
    expect(messages.find((message) => message.role === "user")?.retry).toBeUndefined()
    expect(messages.find((message) => message.terminal)?.terminal).toEqual({
      status: "failed",
      costLimit: { scope: "team", period: "day" },
    })
  })

  it("folds the tries the gateway sent again into one message with one caption", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Refactor the parser",
            status: "failed",
            error: "Provider overloaded (529).",
            parts: [textPart("Reading the parser", 0)],
          }),
          turn({
            turnId: "r1",
            userText: "Refactor the parser",
            retried: true,
            resumedFrom: "e1",
            resumeAttempt: 1,
            status: "completed",
            parts: [textPart("Done", 0)],
          }),
          turn({ turnId: "e2", userText: "Thanks", status: "completed" }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const users = transcript.messages.filter(
      (message) => "role" in message && message.role === "user",
    ) as TurnMessage[]
    expect(users.map((message) => message.id)).toEqual(["e1", "e2"])
    expect(users[0]?.retry).toEqual({
      phase: "recovered",
      tries: 2,
      errors: ["Provider overloaded (529)."],
    })
    expect(users[1]?.retry).toBeUndefined()
    const replies = transcript.messages.filter(
      (message) => "role" in message && message.role === "agent",
    ) as TurnMessage[]
    expect(replies[0]?.id).toBe(replyId("e1"))
    expect(replies[0]?.parts).toEqual([
      { kind: "text", text: "Reading the parser" },
      { kind: "text", text: "Done" },
    ])
    expect(replies.some((reply) => reply.terminal)).toBe(false)
  })

  it("hides a failure the gateway will retry, and puts its due time on the window's clock", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Refactor the parser",
            status: "failed",
            error: "Provider overloaded (529).",
            retryOwed: true,
            retryAtMs: GATEWAY_NOW_MS + 5_000,
          }),
        ],
      }),
      1,
      at,
      7_000,
    )
    const [user] = transcript.messages as TurnMessage[]
    expect(user?.retry).toEqual({
      phase: "waiting",
      tries: 2,
      atMs: 12_000,
      errors: ["Provider overloaded (529)."],
    })
    expect(
      transcript.messages.some((message) => "terminal" in message && message.terminal),
    ).toBe(false)
  })

  it("[ARTIFACT-020] keeps a thread ask working while the gateway owes a retry", () => {
    const ask = (status: "failed", retryOwed: boolean) =>
      (
        transcriptFrom(
          view("c", {
            messages: [
              turn({
                turnId: "e1",
                userText: "Shorten this",
                status,
                error: "Provider overloaded (529).",
                retryOwed,
                artifact: {
                  artifactId: "a".repeat(32),
                  version: 1,
                  commentId: "c".repeat(32),
                },
              }),
            ],
          }),
          1,
          at,
          7_000,
        ).messages as TurnMessage[]
      )[0]?.threadAsk
    expect(ask("failed", true)).toEqual({ executions: ["e1"], working: true })
    expect(ask("failed", false)).toEqual({ executions: ["e1"], working: false })
  })

  describe("[MIDTURN-009] a message that joined a running turn", () => {
    const joined = (turnId: string, steeringOffset: number, userText = turnId) =>
      turn({
        turnId,
        turn: 1,
        userText,
        status: "injected",
        steeringTarget: "run",
        steeringOffset,
      })
    const drawn = (
      messages: SessionMessage[],
      tools: SessionTool[] = [],
      change: Partial<SessionView> = {},
    ) => transcriptFrom(view("c", { messages, tools, ...change }), 1, at, GATEWAY_NOW_MS)
    const rows = (transcript: ReturnType<typeof transcriptFrom>) =>
      transcript.messages.map((message) => [message.role, messageText(message)])
    const run = (change: Partial<SessionMessage> = {}) =>
      turn({
        turnId: "run",
        userText: "mine is PC PNP",
        parts: [toolPart("t1", 0), textPart("Got it.", 62, "m")],
        ...change,
      })
    const search = tool({ turnId: "run", title: "Web search" })

    it("[MIDTURN-009|test|joined-before-the-answer-stands-above-it] stands above the answer when it was sent before the answer began", () => {
      const transcript = drawn([run(), joined("and express entry", 0)], [search])
      expect(rows(transcript)).toEqual([
        ["user", "mine is PC PNP"],
        ["user", "and express entry"],
        ["agent", "Got it."],
      ])
    })

    it("stands between what was written before and after it, in the order sent", () => {
      const transcript = drawn(
        [
          run({
            parts: [
              textPart("Looking.", 0, "a"),
              toolPart("t1", 1),
              textPart("Got it.", 9, "b"),
            ],
          }),
          joined("second", 8),
          joined("first", 5),
        ],
        [search],
      )
      expect(rows(transcript)).toEqual([
        ["user", "mine is PC PNP"],
        ["agent", "Looking."],
        ["user", "first"],
        ["user", "second"],
        ["agent", "Got it."],
      ])
      const ids = transcript.messages.map((message) => message.id)
      expect(new Set(ids).size).toBe(ids.length)
      expect(ids[1]).toBe(replyId("run"))
      expect(ids[4]).toBe(replyId("second"))
    })

    it("[MIDTURN-009|test|how-it-ended-stands-last] puts how the turn ended after the last of it", () => {
      const transcript = drawn(
        [run({ status: "cancelled" }), joined("wait", 63)],
        [search],
      )
      const [, before, , after] = transcript.messages as TurnMessage[]
      expect(rows(transcript).map(([role]) => role)).toEqual([
        "user",
        "agent",
        "user",
        "agent",
      ])
      expect(before?.terminal).toBeUndefined()
      expect(after).toMatchObject({ terminal: { status: "cancelled" }, parts: [] })
    })

    it("[MIDTURN-009|test|what-came-after-the-turn-stands-below-it] puts a note and a switch left after it below the whole answer", () => {
      const transcript = drawn(
        [
          run({ parts: [textPart("One.", 0, "a"), textPart("Two.", 5, "b")] }),
          joined("wait", 5),
        ],
        [],
        {
          notes: [note("left", { afterTurnId: "wait" })],
          handoffs: [
            {
              handoffId: "h",
              kind: "switch",
              atMs: 2,
              afterTurnId: "wait",
              from: { model: "old" },
              to: { model: "new" },
            },
          ],
          unreadable: [{ id: "u", afterTurnId: "wait" }],
        },
      )
      expect(transcript.messages.map((message) => message.role)).toEqual([
        "user",
        "agent",
        "user",
        "agent",
        "unreadable",
        "note",
        "handoff",
      ])
    })

    it("keeps the call that was running when it arrived alive, and nothing finished", () => {
      const live = (status: SessionTool["status"]) =>
        drawn(
          [run({ status: "running", parts: [toolPart("t1", 0)] }), joined("wait", 1)],
          [{ ...search, status }],
        )
      const calling = live("running")
      expect(calling.messages.map((message) => message.role)).toEqual([
        "user",
        "agent",
        "user",
      ])
      expect(calling.messages[1]).toMatchObject({ working: true })
      const called = live("completed")
      expect(called.messages[1]).not.toHaveProperty("working")
      expect(called.messages[1]).toMatchObject({
        splitAnswer: { turnId: "run", ended: false },
      })
      expect(called.activity).not.toBeNull()
    })

    it("stays in its own place when its turn is not listed", () => {
      const transcript = drawn([turn({ userText: "other" }), joined("late", 3)])
      expect(rows(transcript)).toEqual([
        ["user", "other"],
        ["user", "late"],
      ])
    })

    it("cuts nothing when there is nothing of it to show", () => {
      const transcript = drawn([run(), joined("hidden", 62, "")], [search])
      expect(rows(transcript)).toEqual([
        ["user", "mine is PC PNP"],
        ["agent", "Got it."],
      ])
    })

    it("joins the try it arrived in when the turn was sent again", () => {
      const transcript = drawn(
        [
          run({ status: "failed", parts: [textPart("One.", 0, "a")] }),
          joined("wait", 1),
          turn({
            turnId: "again",
            turn: 2,
            userText: "mine is PC PNP",
            retried: true,
            resumedFrom: "run",
            resumeAttempt: 1,
            parts: [textPart("Two.", 0, "b")],
          }),
        ],
        [],
        {
          notes: [
            note("first", { afterTurnId: "wait" }),
            note("second", { afterTurnId: "again" }),
          ],
        },
      )
      expect(rows(transcript)).toEqual([
        ["user", "mine is PC PNP"],
        ["agent", "One."],
        ["user", "wait"],
        ["agent", "Two."],
        ["note", ""],
        ["note", ""],
      ])
      expect(transcript.messages.slice(-2).map((message) => message.id)).toEqual([
        noteId("first"),
        noteId("second"),
      ])
    })
  })

  it("[ARTIFACT-020] follows a thread ask steered into a running turn", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "run", userText: "Write the plan", status: "running" }),
          turn({
            turnId: "ask",
            turn: 1,
            userText: "Shorten this",
            status: "injected",
            steeringTarget: "run",
            steeringOffset: 0,
            artifact: {
              artifactId: "a".repeat(32),
              version: 1,
              commentId: "c".repeat(32),
            },
          }),
        ],
      }),
      1,
      at,
      7_000,
    )
    const ask = (transcript.messages as TurnMessage[]).find(
      (message) => message.threadAsk,
    )?.threadAsk
    expect(ask).toEqual({ executions: ["ask", "run"], working: true })
  })

  it("draws a retry waiting in the queue as the same message, not a second input", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Refactor the parser",
            status: "failed",
            error: "Provider overloaded (529).",
          }),
          turn({
            turnId: "r1",
            userText: "Refactor the parser",
            retried: true,
            resumedFrom: "e1",
            resumeAttempt: 1,
            status: "queued",
          }),
        ],
        pending: [
          {
            turnId: "r1",
            text: "Refactor the parser",
            attachments: [],
            files: [],
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const users = transcript.messages.filter(
      (message) => "role" in message && message.role === "user",
    ) as TurnMessage[]
    expect(users.map((message) => message.id)).toEqual(["e1"])
    expect(users[0]?.retry).toMatchObject({ phase: "running", tries: 2 })
  })

  it("says a spent chain's failure once, under the message, with Send again for words alone", () => {
    const failed = (executionId: string, resumedFrom?: string, resumeAttempt?: number) =>
      turn({
        turnId: executionId,
        userText: "Refactor the parser",
        status: "failed",
        error: "Provider overloaded (529).",
        ...(resumedFrom ? { retried: true, resumedFrom, resumeAttempt } : {}),
      })
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          failed("e1"),
          failed("r1", "e1", 1),
          failed("r2", "r1", 2),
          failed("r3", "r2", 3),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [user] = transcript.messages as TurnMessage[]
    expect(user?.retry).toEqual({
      phase: "failed",
      tries: 4,
      errors: ["Provider overloaded (529)."],
      resend: "Refactor the parser",
    })
    const marked = transcript.messages.filter(
      (message) => "terminal" in message && message.terminal,
    ) as TurnMessage[]
    expect(marked).toHaveLength(1)
    expect(marked[0]?.terminal).toEqual({
      status: "failed",
      error: "Provider overloaded (529).",
      onMessage: true,
    })
  })

  it("says a message was not sent under it, once, with the words to send again", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Use the other branch",
            status: "cancelled",
            notSent: true,
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [user] = transcript.messages as TurnMessage[]
    expect(user?.retry).toEqual({
      phase: "unsent",
      tries: 1,
      errors: [],
      resend: "Use the other branch",
    })
    expect(user?.terminal?.onMessage).toBe(true)
  })

  it("says a first try's failure under the message too, unless its own card says it", () => {
    const plain = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Refactor the parser",
            status: "failed",
            error: "The agent provider reported an error.",
            parts: [textPart("Before the failure.", 0)],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [user, reply] = plain.messages as TurnMessage[]
    expect(user?.retry).toEqual({
      phase: "failed",
      tries: 1,
      errors: ["The agent provider reported an error."],
      resend: "Refactor the parser",
    })
    expect(reply?.terminal?.onMessage).toBe(true)
  })

  it("[APPCHATS-005|adapter|sender-is-the-plugin] carries a plugin's message as the plugin's, sent or waiting", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Sum up the week",
            plugin: "notes",
            status: "failed",
            error: "The agent provider reported an error.",
          }),
        ],
        pending: [
          {
            turnId: "e2",
            text: "And the next",
            plugin: "notes",
            attachments: [],
            files: [],
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [sent] = transcript.messages as TurnMessage[]
    expect(sent?.plugin).toBe("notes")
    expect(sent?.retry?.resend).toBeUndefined()
    expect(JSON.stringify(transcript)).toMatch(
      /And the next.*"plugin":"notes"|"plugin":"notes".*And the next/,
    )
  })

  it("offers Send again only for the person's own words", () => {
    const fromAgent = transcriptFrom(
      view("c", {
        messages: [
          turn({
            turnId: "e1",
            userText: "Report from a thread",
            agent: { sessionId: "t", turnId: "x" },
            status: "failed",
            error: "The agent provider reported an error.",
            parts: [textPart("Before the failure.", 0)],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [user, reply] = fromAgent.messages as TurnMessage[]
    expect(user?.retry).toEqual({
      phase: "failed",
      tries: 1,
      errors: ["The agent provider reported an error."],
    })
    expect(reply?.terminal?.onMessage).toBe(true)
  })

  it("never gives two messages one id, whatever the execution ids", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "a", parts: [textPart("x", 0)] }),
          turn({ turnId: "a/reply", parts: [textPart("y", 0)] }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const ids = transcript.messages.map((message) => message.id)
    expect(new Set(ids).size).toBe(ids.length)
    expect(ids[0]).toBe(inputId("a"))
  })

  it("[PANELASK-016|test|card-in-the-window] an answered question is a part of its own, not words of the agent's", () => {
    const answered = { message: "Which day?", questions: [], choices: [] }
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            parts: [
              textPart("Before", 0),
              {
                ...textPart("Which day?\nSunday", 1),
                kind: "local_notice",
                noticeKind: "question",
                noticeId: "7",
                answered,
              },
            ],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[1]?.parts).toEqual([
      { kind: "text", text: "Before" },
      { kind: "answered", ask: answered },
    ])
  })

  it("joins text the provider names as one message, and nothing else; thoughts are not shown", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            parts: [
              textPart("Hel", 0, "m1"),
              textPart("lo", 1, "m1"),
              { ...textPart("hmm", 2), kind: "thought" },
              textPart("Next", 3, "m2"),
              textPart(" one", 4),
              textPart(" two", 5),
              { ...textPart("Declined", 6), kind: "local_notice", noticeId: "n" },
            ],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[1].parts).toEqual([
      { kind: "text", text: "Hello", messageId: "m1" },
      { kind: "text", text: "Next", messageId: "m2" },
      { kind: "text", text: " one" },
      { kind: "text", text: " two" },
      { kind: "text", text: "Declined" },
    ])
  })

  it("leaves an agent's marker lines out of its answer, and a message of nothing else out of the chat (PANELWORK-003)", () => {
    const marker = '::browser-complete{title="Checked browser availability"}'
    const shown = (parts: ReturnType<typeof textPart>[]) =>
      transcriptFrom(
        view("c", { messages: [turn({ parts })] }),
        1,
        at,
        GATEWAY_NOW_MS,
      ).messages.flatMap((message) => message.parts)
    const answered = shown([
      textPart(marker, 0, "m1"),
      textPart(`The fine is $100.\n${marker}`, 1, "m2"),
    ])
    expect(JSON.stringify(answered)).not.toContain("browser-complete")
    expect(answered).toContainEqual({
      kind: "text",
      text: "The fine is $100.",
      messageId: "m2",
    })
    expect(JSON.stringify(shown([textPart(marker, 0, "m1")]))).not.toContain(
      "browser-complete",
    )
  })

  it("says the agent works while the last thing it wrote is a marker (PANELWORK-003)", () => {
    const parts = [textPart('::browser-complete{title="Checked"}', 0, "m1")]
    const messages = [turn({ status: "running", parts })]
    const shown = transcriptFrom(view("c", { messages }), 1, at, GATEWAY_NOW_MS)
    expect(shown.activity?.label).toBe("Thinking")
  })

  it("keeps one text run across invisible tool parts of the same message", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            parts: [
              textPart("The quick ", 0, "m1"),
              toolPart("missing-tool", 1),
              textPart("brown ", 2, "m1"),
              toolPart("plan-call", 3),
              {
                offset: 4,
                kind: "thought",
                messageId: "m1",
                text: "checking",
                toolId: "",
                noticeId: "",
              },
              textPart("fox.", 5, "m1"),
              toolPart("visible-tool", 6),
              textPart(" Jumps.", 7, "m1"),
            ],
          }),
        ],
        tools: [
          tool({
            toolId: "plan-call",
            mcp: { server: "nessa-agents", tool: "update_plan" },
          }),
          tool({
            toolId: "visible-tool",
            title: "Read file",
            kind: "read",
            steps: [
              {
                toolId: "sub-1",
                title: "Read nested",
                kind: "read",
                status: "completed",
              },
            ],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[1].parts).toEqual([
      { kind: "text", text: "The quick brown fox.", messageId: "m1" },
      {
        kind: "step",
        step: "read",
        label: "Read file",
        id: "visible-tool",
        status: "completed",
        steps: [
          {
            kind: "step",
            step: "read",
            label: "Read nested",
            id: "sub-1",
            status: "completed",
          },
        ],
      },
      { kind: "text", text: " Jumps.", messageId: "m1" },
    ])
  })

  it("reads a tool's kind into the window's four, the rest as run", () => {
    const kinds = [
      "read",
      "edit",
      "delete",
      "move",
      "search",
      "fetch",
      "execute",
      "think",
      "",
    ] as const
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ parts: kinds.map((_, index) => toolPart(`t${index}`, index)) }),
        ],
        tools: kinds.map((kind, index) => tool({ toolId: `t${index}`, kind })),
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(
      transcript.messages[1].parts.map((part) =>
        part.kind === "step" ? part.step : null,
      ),
    ).toEqual(["read", "edit", "edit", "edit", "search", "search", "run", "run", "run"])
  })

  it("lets go a tool part the bounded view has no tool for", () => {
    const transcript = transcriptFrom(
      view("c", { messages: [turn({ parts: [toolPart("gone", 0)] })] }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages).toHaveLength(1)
  })

  it("shows inputs still waiting after the turns, once each", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ turnId: "e1", status: "queued" })],
        pending: [
          {
            turnId: "e1",
            text: "Chart the sales",
            attachments: [],
            files: [],
            mode: "queued",
          },
          {
            turnId: "e2",
            text: "And costs",
            attachments: [],
            files: [],
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(
      transcript.messages.map((message) => [message.id, messageText(message)]),
    ).toEqual([
      ["e1", "Chart the sales"],
      ["e2", "And costs"],
    ])
    expect(
      transcript.messages.map((message) => "waiting" in message && message.waiting),
    ).toEqual([false, true])
  })

  it("offers no Send again for a failed Nessa nudge: its words are Nessa's, not the person's", () => {
    const failed = (executionId: string, resumedFrom?: string, resumeAttempt?: number) =>
      turn({
        turnId: executionId,
        userText:
          "[Unshown files] Your turn wrote or named `report.md` but did not show them.\nShow each with publish_file, then refer to it by its name.",
        status: "failed",
        error: "Provider overloaded (529).",
        ...(resumedFrom ? { retried: true, resumedFrom, resumeAttempt } : {}),
      })
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          failed("nudge-e1"),
          failed("r1", "nudge-e1", 1),
          failed("r2", "r1", 2),
          failed("r3", "r2", 3),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const [user] = transcript.messages as TurnMessage[]
    expect(user?.nudge).toEqual(["report.md"])
    expect(user?.retry?.phase).toBe("failed")
    expect(user?.retry && "resend" in user.retry).toBe(false)
  })

  it("draws a Nessa nudge waiting behind a turn as its quiet line, as it will be once listed", () => {
    const nudge = {
      turnId: "nudge-e1",
      text: "[Unshown files] Your turn wrote or named `report.md` but did not show them.\nShow each with publish_file, then refer to it by its name.",
      attachments: [],
      files: [],
      mode: "queued" as const,
    }
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ turnId: "e1", status: "running" })],
        pending: [nudge],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const waiting = transcript.messages.find((message) => message.id === "nudge-e1")
    expect(waiting && "nudge" in waiting && waiting.nudge).toEqual(["report.md"])
  })

  it("ends a turn's reply with the files it published, and puts the rest after the last turn", () => {
    const file = (name: string, executionId?: string) => ({
      ...(executionId === undefined ? {} : { turnId: executionId }),
      artifactId: Buffer.from(name).toString("hex").padEnd(32, "0").slice(0, 32),
      version: 1,
      source: { kind: "lease" as const, lease: "lease-1" },
      actor: { kind: "agent" as const, person: "owner", surface: "panel" },
      recordedAtMs: 0,
      name,
      digest: `sha256:${"a".repeat(64)}`,
      mediaType: "image/png",
      size: 3,
    })
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "e1", parts: [textPart("Charted", 0)] }),
          turn({ turnId: "e2", userText: "Again" }),
        ],
        artifacts: [
          file("chart.png", "e1"),
          file("loose.png"),
          file("again.png", "e2"),
          file("older.png", "e0"),
        ],
        pending: [
          {
            turnId: "e3",
            text: "Waiting",
            attachments: [],
            files: [],
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const shown = transcript.messages.map((message) => [
      message.id,
      message.parts.map((part) =>
        part.kind === "file" ? `file:${part.name}` : part.kind,
      ),
    ])
    expect(shown).toEqual([
      [publishedBeforeId, ["file:older.png"]],
      [inputId("e1"), ["text"]],
      [replyId("e1"), ["text", "file:chart.png"]],
      [inputId("e2"), ["text"]],
      [replyId("e2"), ["file:again.png"]],
      [publishedAfterId, ["file:loose.png"]],
      [inputId("e3"), ["text"]],
    ])
    expect(transcript.messages[2]!.parts[1]).toEqual({
      kind: "file",
      artifactId: Buffer.from("chart.png").toString("hex").padEnd(32, "0"),
      version: 1,
      name: "chart.png",
      digest: `sha256:${"a".repeat(64)}`,
      mediaType: "image/png",
      size: 3,
    })
    expect(new Set(transcript.messages.map((message) => message.id)).size).toBe(7)
  })

  it("says when its files could not be read instead of listing none", () => {
    const read = (change: Parameters<typeof view>[1]) =>
      transcriptFrom(view("c", change), 1, at, GATEWAY_NOW_MS)
    const unread = read({ artifactsUnread: true })
    expect(unread.publishedUnread).toBe(true)
    expect(unread.published).toBeUndefined()
    const none = read({})
    expect(none.publishedUnread).toBeUndefined()
    expect(none.published).toEqual([])
  })

  it("shows each note as a row of its own right after the turn or waiting input it followed, and one left before any turn or after a dropped turn first", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "e1", parts: [textPart("Charted", 0)] }),
          turn({ turnId: "e2", userText: "Again" }),
        ],
        artifacts: [
          {
            turnId: "e1",
            artifactId: "c".repeat(32),
            version: 1,
            source: { kind: "lease", lease: "lease-1" },
            actor: {
              kind: "agent",
              person: "owner",
              surface: "panel",
              turnId: "e1",
            },
            recordedAtMs: 0,
            name: "chart.png",
            digest: `sha256:${"a".repeat(64)}`,
            mediaType: "image/png",
            size: 3,
          },
        ],
        notes: [
          note("first"),
          note("dropped", { afterTurnId: "e0" }),
          note("after-e1", { afterTurnId: "e1" }),
          note("unlisted", { afterTurnId: "e3" }),
          note("after-e2", {
            afterTurnId: "e2",
            delivery: "next_turn",
            deliveryState: "retired",
            retiredReason: "expired",
            author: { kind: "grant", surface: "phone" },
          }),
        ],
        pending: [
          {
            turnId: "e3",
            text: "Waiting",
            attachments: [],
            files: [],
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => [message.id, message.role])).toEqual([
      [noteId("first"), "note"],
      [noteId("dropped"), "note"],
      [inputId("e1"), "user"],
      [replyId("e1"), "agent"],
      [noteId("after-e1"), "note"],
      [inputId("e2"), "user"],
      [noteId("after-e2"), "note"],
      [inputId("e3"), "user"],
      [noteId("unlisted"), "note"],
    ])
    const shown = transcript.messages.find((message) => message.id === noteId("after-e2"))
    expect(shown?.note).toEqual({
      id: "after-e2",
      text: "Note after-e2",
      author: { kind: "grant", surface: "phone" },
      deliveryState: "retired",
      retiredReason: "expired",
      afterTurnId: "e2",
    })
    expect(shown?.parts).toEqual([])
    expect(messageText(shown!)).toBe("")
    expect(new Set(transcript.messages.map((message) => message.id)).size).toBe(9)
  })

  it("shows a record it could not read as its own line after the turn it followed, and one with no turn first", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ turnId: "e1", parts: [textPart("Charted", 0)] })],
        unreadable: [{ id: "3" }, { id: "9", afterTurnId: "e1" }],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => [message.id, message.role])).toEqual([
      [unreadableId("3"), "unreadable"],
      [inputId("e1"), "user"],
      [replyId("e1"), "agent"],
      [unreadableId("9"), "unreadable"],
    ])
    const line = transcript.messages.find((message) => message.role === "unreadable")
    expect(line && "unreadable" in line ? line.unreadable : null).toEqual({ id: "3" })
    expect(messageText(transcript.messages[0]!)).toBe("")
    expect(new Set(transcript.messages.map((message) => message.id)).size).toBe(4)
  })

  it("draws a switch as a line after the turn it followed, and a fork's copied turns first, then its line", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "e1", parts: [textPart("Charted", 0)] }),
          turn({ turnId: "e2", parts: [textPart("Sailed", 0)] }),
        ],
        notes: [note("n1", { afterTurnId: "e1" })],
        handoffs: [
          {
            handoffId: "fork",
            kind: "fork",
            atMs: 1,
            turns: [
              {
                said: "Plan a trip",
                reply: "Lisbon",
                agent: { sessionId: "source-chat", turnId: "source-turn" },
              },
              { reply: "Only a reply" },
              { said: "Sum it up", plugin: "semester-notes" },
            ],
            omittedTurns: 2,
          },
          {
            handoffId: "switch",
            kind: "switch",
            atMs: 2,
            afterTurnId: "e1",
            from: { agent: "claude", model: "claude-opus-5" },
            to: { agent: "codex", model: "gpt-6-astra" },
          },
          {
            handoffId: "restart",
            kind: "restart",
            atMs: 3,
            afterTurnId: "e2",
            to: { model: "gpt-6-astra" },
          },
          {
            handoffId: "dropped",
            kind: "switch",
            atMs: 0,
            afterTurnId: "e0",
            from: { model: "old" },
            to: { agent: "claude", model: "claude-opus-5" },
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[0]).toMatchObject({
      role: "user",
      agent: { sessionId: "source-chat", turnId: "source-turn" },
    })
    expect(transcript.messages[3]).toMatchObject({
      role: "user",
      plugin: "semester-notes",
    })
    expect(transcript.messages.map((message) => [message.id, message.role])).toEqual([
      [`${handoffId("fork")}/0`, "user"],
      [`${handoffId("fork")}/0/reply`, "agent"],
      [`${handoffId("fork")}/1/reply`, "agent"],
      [`${handoffId("fork")}/2`, "user"],
      [handoffId("fork"), "handoff"],
      [handoffId("dropped"), "handoff"],
      [inputId("e1"), "user"],
      [replyId("e1"), "agent"],
      [noteId("n1"), "note"],
      [handoffId("switch"), "handoff"],
      [inputId("e2"), "user"],
      [replyId("e2"), "agent"],
      [handoffId("restart"), "handoff"],
    ])
    const lines = transcript.messages.flatMap((message) =>
      message.role === "handoff" ? [message.handoff] : [],
    )
    expect(lines).toEqual([
      { kind: "fork", omittedTurns: 2 },
      {
        kind: "switch",
        from: { model: "old" },
        to: { agent: "claude", model: "claude-opus-5" },
      },
      {
        kind: "switch",
        from: { agent: "claude", model: "claude-opus-5" },
        to: { agent: "codex", model: "gpt-6-astra" },
      },
      { kind: "restart", to: { model: "gpt-6-astra" } },
    ])
    expect(messageText(transcript.messages[0]!)).toBe("Plan a trip")
    expect(new Set(transcript.messages.map((message) => message.id)).size).toBe(13)
  })

  it("ends with one line when more records could not be read than the view lists", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ turnId: "e1", parts: [textPart("Charted", 0)] })],
        unreadable: [{ id: "3" }],
        unreadableTruncated: true,
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.at(-1)).toEqual({
      id: unreadableOverflowId,
      role: "unreadable-overflow",
      at: 42,
      parts: [],
    })
    expect(messageText(transcript.messages.at(-1)!)).toBe("")
  })

  it("puts a note left between two inputs waiting right after the first, as the gateway lists them", () => {
    const queued = (executionId: string, text: string) => ({
      turnId: executionId,
      text,
      attachments: [],
      files: [],
      mode: "queued" as const,
    })
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "e1", parts: [textPart("Done", 0)] }),
          turn({ turnId: "q1", userText: "First waiting", status: "queued" }),
          turn({ turnId: "q2", userText: "Second waiting", status: "queued" }),
        ],
        pending: [queued("q1", "First waiting"), queued("q2", "Second waiting")],
        notes: [
          note("between", { afterTurnId: "q1" }),
          note("after-q2", { afterTurnId: "q2" }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => message.id)).toEqual([
      inputId("e1"),
      replyId("e1"),
      inputId("q1"),
      noteId("between"),
      inputId("q2"),
      noteId("after-q2"),
    ])
  })

  it("draws an input waiting that the view lists apart from its turns after every turn, its note right after it, as the panel does", () => {
    const queued = (executionId: string, text: string) => ({
      turnId: executionId,
      text,
      attachments: [],
      files: [],
      mode: "queued" as const,
    })
    const transcript = transcriptFrom(
      view("c", {
        truncated: true,
        messages: [
          turn({ turnId: "e1", parts: [textPart("Done", 0)] }),
          turn({ turnId: "q1", userText: "Listed waiting", status: "queued" }),
        ],
        pending: [queued("p0", "Unlisted waiting"), queued("q1", "Listed waiting")],
        notes: [note("after-p0", { afterTurnId: "p0" })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages.map((message) => message.id)).toEqual([
      inputId("e1"),
      replyId("e1"),
      inputId("q1"),
      inputId("p0"),
      noteId("after-p0"),
    ])
    expect(transcript.latestInputId).toBe("p0")
  })

  it("names a note apart from every input, reply and list of published files", () => {
    for (const messageId of ["reply", "published", "a/b", "/note:x", ""])
      expect(noteId(messageId)).toMatch(/^\/note:[^/]*$/)
    expect(noteId("a/b")).not.toBe(noteId("a%002Fb"))
    expect([
      inputId("x"),
      replyId("x"),
      publishedAfterId,
      publishedBeforeId,
    ]).not.toContain(noteId("x"))
  })

  it("D17 (#390): says which app wrote a turn, waiting or not, and nothing of the person's own", () => {
    const app = { turnId: "e0", toolId: "t0", server: "charts", tool: "show" }
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({ turnId: "e1", mcpApp: app }),
          turn({ turnId: "e2", userText: "mine" }),
        ],
        pending: [
          {
            turnId: "e3",
            text: "Plot May",
            attachments: [],
            files: [],
            mcpApp: app,
            mode: "queued",
          },
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    const users = transcript.messages.filter((message) => message.role === "user")
    expect(users.map((message) => [message.parts, message.app])).toEqual([
      [[{ kind: "text", text: "Chart the sales" }], { server: "charts", tool: "show" }],
      [[{ kind: "text", text: "mine" }], undefined],
      [[{ kind: "text", text: "Plot May" }], { server: "charts", tool: "show" }],
    ])
    expect(users[2]).not.toHaveProperty("delivery")
  })

  it("says what a running turn does until its reply streams, then nothing", () => {
    const working = transcriptFrom(
      view("c", {
        messages: [turn({ status: "running", parts: [toolPart("t1", 0)] })],
        tools: [tool({ title: "Reading files" })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(working.activity).toEqual({ label: "Reading files", since: 42 })
    const thinking = transcriptFrom(
      view("c", { messages: [turn({ status: "running" })] }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(thinking.activity?.label).toBe("Thinking")
    const streaming = transcriptFrom(
      view("c", { messages: [turn({ status: "running", parts: [textPart("Hi", 0)] })] }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(streaming.activity).toBeNull()
    expect(
      transcriptFrom(view("c", { messages: [turn()] }), 1, at, GATEWAY_NOW_MS).activity,
    ).toBeNull()
  })

  it("marks a reply working while its turn runs or waits, and settled once it ended however it ended", () => {
    const reply = (status: SessionMessage["status"]) =>
      transcriptFrom(
        view("c", {
          messages: [turn({ status, parts: [toolPart("t1", 0)] })],
          tools: [tool({ title: "Reading files" })],
        }),
        1,
        at,
        GATEWAY_NOW_MS,
      ).messages.find((message) => message.role === "agent")
    expect(reply("running")).toMatchObject({ working: true })
    expect(reply("queued")).toMatchObject({ working: true })
    for (const ended of ["completed", "failed", "cancelled", "unresolved"] as const)
      expect(reply(ended), ended).not.toHaveProperty("working")
  })

  it("lists a review it has not read yet as loading, and offers no answer on it until it is read", () => {
    const entry = {
      reviewId: reviewKey(0),
      origin: "harness" as const,
      toolName: "Write",
    }
    const listed = view("c", {
      messages: [turn({ status: "running" })],
      permissions: [entry],
    })
    for (const [details, loading] of [
      [[], "reading"],
      [[{ state: "loading", entry }], "reading"],
      [[{ state: "failed", entry, error: new Error("unavailable") }], "failed"],
    ] as const) {
      const approval = transcriptFrom(listed, 1, at, GATEWAY_NOW_MS, details)
        .approvals[0]!
      expect(approval).toMatchObject({
        id: reviewKey(0),
        command: "Write",
        loading,
        options: [],
      })
      expect(shownWhole(approval)).toBe(false)
    }
  })

  it("projects every review the view lists, in its order, each loading on its own", () => {
    const entries = [0, 1, 2].map((index) => ({
      reviewId: reviewKey(index),
      origin: "harness" as const,
      toolName: `Tool${index}`,
    }))
    const listed = view("c", {
      messages: [turn({ status: "running" })],
      permissions: entries,
    })
    const failed = {
      state: "failed",
      entry: entries[0],
      error: new Error("unavailable"),
    } as const
    const { approvals } = transcriptFrom(listed, 1, at, GATEWAY_NOW_MS, [failed])
    expect(
      approvals.map((approval) => [approval.id, approval.command, approval.loading]),
    ).toEqual([
      [reviewKey(0), "Tool0", "failed"],
      [reviewKey(1), "Tool1", "reading"],
      [reviewKey(2), "Tool2", "reading"],
    ])
  })

  it("[PAGEUI-009|test|ask-from-gateway] shows all that the gateway says an agent would publish", () => {
    const publish = {
      artifactId: "0".repeat(32),
      version: 4,
      title: "Trip planner",
      kind: "app",
      access: "public",
      together: true,
      pageId: `page_${"1".repeat(32)}`,
      url: "https://trip-planner-sam.nessa.page",
      takenDown: true,
      note: "Added a packing list",
    } as const
    const shown = (asked: SessionPermission["publish"]) =>
      reviewedTranscript({
        messages: [turn({ status: "running" })],
        permissions: [
          {
            turnId: "e1",
            permissionId: "p1",
            toolId: "t1",
            title: "Publish",
            toolName: "publish_page",
            argumentsJson: "{}",
            options: [],
            origin: { kind: "harness" },
            ask: "tool",
            ...(asked ? { publish: asked } : {}),
          },
        ],
      }).approvals[0]?.publish
    expect(shown(publish)).toEqual(publish)
    expect(shown(undefined)).toBeUndefined()
    const { pageId, url, note, ...first } = publish
    expect(shown(first)).toEqual(first)
    expect([pageId, url, note].every(Boolean)).toBe(true)
  })

  it("asks a pending permission as an approval, under an id that names the review", () => {
    const transcript = reviewedTranscript({
      messages: [turn({ status: "running" })],
      permissions: [
        {
          turnId: "e/1",
          permissionId: "p%2",
          toolId: "t1",
          title: "Tool permission",
          options: [{ id: "a", label: "Allow", effect: "allow", remembers: false }],
          toolName: "bash",
          origin: { kind: "harness" },
          ask: "tool",
          argumentsJson: '{"command":"rm -rf build"}',
        },
      ],
    })
    expect(transcript.approvals[0]).toMatchObject({
      command: 'bash {"command":"rm -rf build"}',
      reason: "Tool permission",
      origin: { kind: "agent" },
      options: [{ id: "a", label: "Allow", choice: "once" }],
      ask: "tool",
    })
    expect(transcript.approvals[0]?.deadline).toBeUndefined()
    const waiting = reviewedTranscript({
      messages: [turn({ status: "running" })],
      permissions: [
        {
          turnId: "e/1",
          permissionId: "p%2",
          toolId: "t1",
          title: "Tool permission",
          options: [{ id: "a", label: "Allow", effect: "allow", remembers: false }],
          toolName: "bash",
          origin: { kind: "harness" },
          ask: "tool",
          argumentsJson: '{"command":"rm -rf build"}',
          deadline: {
            waitMs: 30_000,
            dueAtMs: 1_700_000_030_000,
            effect: "deny",
            reason:
              "No human answered in time. Continue without this tool or try another approach.",
            stopsTurn: true,
          },
        },
      ],
    })
    expect(waiting.approvals[0]?.deadline).toEqual({
      waitMs: 30_000,
      dueAtMs: 1_700_000_030_000,
      effect: "deny",
      reason:
        "No human answered in time. Continue without this tool or try another approach.",
      stopsTurn: true,
    })
    expect(reviewOf(transcript.approvals[0]!.id)).toBe(reviewKey(0))
  })

  it("puts the deadline on the window's clock, so a clock ahead or behind the gateway's counts down the same", () => {
    const asked = (skewMs: number) => {
      const receivedAtMs = GATEWAY_NOW_MS + skewMs
      const transcript = reviewedTranscript(
        {
          permissions: [
            {
              turnId: "e1",
              permissionId: "p1",
              toolId: "t1",
              title: "Tool permission",
              options: [{ id: "d", label: "Deny", effect: "deny", remembers: false }],
              toolName: "bash",
              origin: { kind: "harness" },
              ask: "tool",
              argumentsJson: "{}",
              deadline: {
                waitMs: 30_000,
                dueAtMs: GATEWAY_NOW_MS + 30_000,
                effect: "deny",
                reason: "No human answered in time.",
                stopsTurn: false,
              },
            },
          ],
        },
        receivedAtMs,
      )
      return { deadline: transcript.approvals[0]!.deadline!, receivedAtMs }
    }
    for (const skewMs of [0, 60_000, -60_000]) {
      const { deadline, receivedAtMs } = asked(skewMs)
      expect(deadline.dueAtMs - receivedAtMs, `skew ${skewMs}`).toBe(30_000)
      expect(deadlinePendingLine(deadline, receivedAtMs)).toBe(
        "If nobody answers within 30 seconds, this is denied automatically.",
      )
    }
  })
})

describe("who asks for an approval (#436)", () => {
  const asked = (
    origin: SessionPermission["origin"],
    ask: SessionPermission["ask"] = "tool",
  ) =>
    reviewedTranscript({
      messages: [turn({ status: "completed" })],
      permissions: [
        {
          turnId: "e1",
          permissionId: "app-1",
          toolId: "t1",
          title: "An app asks to run app_delete_row on mcptest",
          options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
          toolName: "app_delete_row",
          origin,
          ask,
          argumentsJson: "{}",
        },
      ],
    }).approvals[0]

  it("carries each offered answer in the view's order and words, and none it did not offer (#444)", () => {
    const approval = asked({ kind: "harness" })
    expect(approval?.options).toEqual([{ id: "allow", label: "Allow", choice: "once" }])
    const remembered = reviewedTranscript({
      messages: [turn({ status: "completed" })],
      permissions: [
        {
          turnId: "e1",
          permissionId: "p",
          toolId: "t1",
          title: "Run it",
          options: [
            { id: "allow-once", label: "Allow", effect: "allow", remembers: false },
            {
              id: "nessa.remember.allow",
              label: "Always allow this command",
              effect: "allow",
              remembers: true,
            },
            {
              id: "nessa.remember.deny",
              label: "Never allow this command",
              effect: "deny",
              remembers: true,
            },
            {
              id: "allow_always",
              label: "Always allow",
              effect: "allow",
              remembers: true,
            },
          ],
          toolName: "bash",
          origin: { kind: "harness" },
          ask: "tool",
          argumentsJson: "{}",
        },
      ],
    }).approvals[0]
    expect(remembered?.options).toEqual([
      { id: "allow-once", label: "Allow", choice: "once" },
      {
        id: "nessa.remember.allow",
        label: "Always allow this command",
        choice: "always",
      },
      { id: "nessa.remember.deny", label: "Never allow this command", choice: "deny" },
      { id: "allow_always", label: "Always allow", choice: "always" },
    ])
    const agentKeeps = reviewedTranscript({
      messages: [turn({ status: "completed" })],
      permissions: [
        {
          turnId: "e1",
          permissionId: "p",
          toolId: "t1",
          title: "Read issue",
          options: [
            { id: "allow-once", label: "Yes", effect: "allow", remembers: false },
            { id: "reject-once", label: "No", effect: "deny", remembers: false },
            {
              id: "allow_always",
              label: "Yes, and don't ask again for Read Issue commands",
              effect: "allow",
              remembers: true,
            },
            {
              id: "reject_always",
              label: "No, never",
              effect: "deny",
              remembers: true,
            },
          ],
          toolName: "read_issue",
          origin: { kind: "harness" },
          ask: "tool",
          argumentsJson: "{}",
        },
      ],
    }).approvals[0]
    expect(agentKeeps?.options.map((option) => option.choice)).toEqual([
      "once",
      "deny",
      "always",
      "deny",
    ])
    const both = reviewedTranscript({
      messages: [turn({ status: "completed" })],
      permissions: [
        {
          turnId: "e1",
          permissionId: "p",
          toolId: "t1",
          title: "Run it",
          options: [
            { id: "opt-b", label: "Nope", effect: "deny", remembers: false },
            { id: "opt-a", label: "Sure", effect: "allow", remembers: false },
          ],
          toolName: "bash",
          origin: { kind: "harness" },
          ask: "tool",
          argumentsJson: "{}",
        },
      ],
    }).approvals[0]
    expect(both?.options).toEqual([
      { id: "opt-b", label: "Nope", choice: "deny" },
      { id: "opt-a", label: "Sure", choice: "once" },
    ])
  })

  it("O1: a review the agent's harness asked for is the agent's", () => {
    expect(asked({ kind: "harness" })?.origin).toEqual({ kind: "agent" })
  })

  it("O2: a review an app asked for is the app's, naming its server and the tool", () => {
    expect(
      asked({ kind: "mcpApp", server: "mcptest", tool: "app_delete_row" })?.origin,
    ).toEqual({ kind: "app", server: "mcptest", tool: "app_delete_row" })
  })

  it("D19 (#390): carries what the review asks as the gateway says it", () => {
    const app = { kind: "mcpApp", server: "mcptest", tool: "show_rows" } as const
    expect(asked(app, "message")?.ask).toBe("message")
    expect(asked(app, "tool")?.ask).toBe("tool")
    expect(asked({ kind: "harness" }, "tool")?.ask).toBe("tool")
  })
})

describe("approval ids", () => {
  it("read back only what they wrote", () => {
    const id = approvalId({ reviewId: reviewKey(7), origin: "harness", toolName: "bash" })
    expect(reviewOf(id)).toBe(reviewKey(7))
    for (const foreign of [
      "",
      "a",
      "a/b/c",
      "a%/b",
      "%zz/b",
      reviewKey(0xab).toUpperCase(),
    ])
      expect(reviewOf(foreign)).toBeNull()
  })
})

describe("a list row as a summary", () => {
  it("moves a running turn's start onto the window's clock and keeps its plan", () => {
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    const context = {
      model,
      waitingOnPerson: false,
      onWindowClock: (ms: number) => ms + 1_000,
    }
    const plan = { completed: 1, inProgress: 1, total: 4 }
    const said = summaryFrom(
      row("a", { running: true, runningSinceMs: 5_000, plan }),
      context,
    )
    expect(said.runningSince).toBe(6_000)
    expect(said.runningSinceOnGateway).toBe(5_000)
    expect(said.plan).toEqual(plan)
    const settled = summaryFrom(row("a", { plan }), context)
    expect(settled.runningSince).toBeUndefined()
    expect(settled.plan).toEqual(plan)
    expect(sameSummary(said, { ...said, plan: { ...plan, completed: 2 } })).toBe(false)
    expect(sameSummary(said, { ...said, runningSince: 6_001 })).toBe(false)
  })

  it("is running, waiting on the person, or idle", () => {
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    expect(
      summaryFrom(row("a", { running: true }), {
        model,
        waitingOnPerson: false,
        onWindowClock: (ms) => ms,
      }).status,
    ).toBe("running")
    expect(
      summaryFrom(row("a", { running: true }), {
        model,
        waitingOnPerson: true,
        onWindowClock: (ms) => ms,
      }).status,
    ).toBe("needs-you")
    expect(
      summaryFrom(row("a"), { model, waitingOnPerson: false, onWindowClock: (ms) => ms })
        .status,
    ).toBe("idle")
  })

  it("waits on the person while an agent's ask is on its row, followed or not", () => {
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    const ask = {
      askId: "0123456789abcdef0123456789abcdef",
      question: "Ship it?",
      choices: [
        { label: "Ship", consequence: "It goes out." },
        { label: "Wait", consequence: "It waits." },
      ],
      recommended: 0,
      reason: "Checks passed.",
      askedAtMs: 5,
    }
    const said = summaryFrom(row("a", { running: true, ask }), {
      model,
      waitingOnPerson: false,
      onWindowClock: (ms: number) => ms,
    })
    expect(said.status).toBe("needs-you")
    expect(said.ask).toEqual({
      askId: ask.askId,
      question: "Ship it?",
      choices: ask.choices,
      recommended: 0,
      reason: "Checks passed.",
    })
    const helped = (extra: { shownAtMs?: number }, running: boolean) =>
      summaryFrom(
        row("a", { running, ask: { ...ask, screeningDeadlineMs: 90, ...extra } }),
        { model, waitingOnPerson: false, onWindowClock: (ms) => ms },
      ).status
    expect(helped({}, true)).toBe("running")
    expect(helped({}, false)).toBe("idle")
    expect(helped({ shownAtMs: 60 }, false)).toBe("needs-you")
    const again = summaryFrom(row("a", { running: true, ask }), {
      model,
      waitingOnPerson: false,
      onWindowClock: (ms: number) => ms,
    })
    expect(sameSummary(said, again)).toBe(true)
    const next = summaryFrom(
      row("a", { running: true, ask: { ...ask, askId: "f".repeat(32) } }),
      { model, waitingOnPerson: false, onWindowClock: (ms) => ms },
    )
    expect(sameSummary(said, next)).toBe(false)
  })

  it("[DPILL-012|test|blocked-before-running] keeps an asking agent's running turn, so the queue puts a blocked agent's ask first", () => {
    const model = { provider: "anthropic", modelId: "claude-opus-5" }
    const ask = (askId: string) => ({
      askId,
      question: "Ship it?",
      choices: [
        { label: "Ship", consequence: "It goes out.", undo: "no" as const },
        { label: "Wait", consequence: "It waits." },
      ],
      recommended: 0,
      reason: "Checks passed.",
      askedAtMs: 5,
    })
    const listed = (id: string, running: boolean, updatedAtMs: number) => ({
      ...summaryFrom(row(id, { running, ask: ask(id.repeat(32)), updatedAtMs }), {
        model,
        waitingOnPerson: false,
        onWindowClock: (ms: number) => ms,
      }),
      revision: 1,
    })
    const working = listed("a", true, 1)
    const blocked = listed("b", false, 2)
    expect(working).toMatchObject({ status: "needs-you", running: true })
    expect(blocked).not.toHaveProperty("running")
    expect(sameSummary(working, { ...working, running: undefined })).toBe(false)
    const queue = waitingDecisions([working, blocked])
    expect(queue.map((each) => [each.sessionId, each.blocking])).toEqual([
      ["b", true],
      ["a", false],
    ])
  })
})

describe("the model a session runs on", () => {
  it("is the gateway listing's entry for what the gateway runs, or none it does not list", () => {
    const listed = { provider: "openai", modelId: "gpt-6-astra" }
    const runs = (model: string) =>
      view("c", {
        model,
        runtime: {
          model: "runtime-model-not-the-selection",
          provider: "codex",
          workspace: "/",
          agent: "codex",
          modelName: "Some model",
          contextWindowTokens: 1,
          reasoning: true,
        },
      })
    expect(runningModel(runs(listed.modelId), undefined)).toBeUndefined()
    expect(runningModel(runs(listed.modelId), fixtureListing)).toEqual({
      provider: listed.provider,
      modelId: listed.modelId,
    })
    expect(
      runningModel(runs("a-model-no-catalogue-lists"), fixtureListing),
    ).toBeUndefined()
    expect(
      runningModel(view("c", { runtime: undefined }), fixtureListing),
    ).toBeUndefined()
    expect(
      runningModel(
        view("c", { agent: "codex", model: listed.modelId, runtime: undefined }),
        fixtureListing,
      ),
    ).toEqual({
      provider: listed.provider,
      modelId: listed.modelId,
    })
  })

  it("is said as the known one, else the gateway's default, else none", () => {
    const known = { provider: "openai", modelId: "gpt-5" }
    const gatewayDefault = { provider: "openai", modelId: "gpt-5.6-terra" }
    expect(modelFor(known, gatewayDefault)).toBe(known)
    expect(modelFor(undefined, gatewayDefault)).toBe(gatewayDefault)
    expect(modelFor(undefined, undefined)).toEqual({ provider: "", modelId: "" })
  })
})

describe("usage limits", () => {
  it("compares the reset on the gateway timeline", () => {
    const reset = GATEWAY_NOW_MS + 30_000
    const receivedAt = GATEWAY_NOW_MS + 120_000
    const transcript = transcriptFrom(
      view("limit", {
        usageLimitAutoContinue: true,
        messages: [
          turn({
            status: "failed",
            usageLimit: {
              provider: "claude",
              recovery: "timed_reset",
              resetsAtMs: reset,
            },
          }),
        ],
      }),
      1,
      at,
      receivedAt,
    )
    expect(transcript.messages[0]).toMatchObject({
      usageLimit: {
        resetsAtMs: reset,
        resetsAtClientMs: receivedAt + 30_000,
      },
    })
    const past = GATEWAY_NOW_MS - 10_000
    const slow = GATEWAY_NOW_MS - 120_000
    const later = transcriptFrom(
      view("later", {
        messages: [
          turn({
            status: "failed",
            usageLimit: {
              provider: "claude",
              recovery: "timed_reset",
              resetsAtMs: past,
            },
          }),
        ],
      }),
      1,
      at,
      slow,
    )
    expect(later.messages[0]).toMatchObject({
      usageLimit: { resetsAtMs: past, resetsAtClientMs: slow - 10_000 },
    })
  })

  it("keeps the classification and the gateway preference, without a diagnostic", () => {
    const source = view("limit", {
      usageLimitAutoContinue: false,
      messages: [
        turn({
          status: "failed",
          usageLimit: {
            provider: "codex",
            recovery: "unknown",
          },
        }),
      ],
    })
    const transcript = transcriptFrom(source, 1, at, GATEWAY_NOW_MS)
    expect(transcript.usageLimitAutoContinue).toBe(false)
    expect(transcript.messages[0]).toMatchObject({
      role: "user",
      executionId: "e1",
      usageLimit: { provider: "codex", recovery: "unknown" },
      terminal: { status: "failed" },
    })
    expect(transcript.messages[0]).not.toHaveProperty("requiredWorkFailed")
    const marked = transcript.messages[0]
    if (marked && "terminal" in marked)
      expect(marked.terminal).not.toHaveProperty("error")
  })
})

describe("provider authentication recovery", () => {
  it("uses only the latest turn's typed refusal, never its diagnostic text", () => {
    const source = view("auth")
    source.messages = [turn({ status: "failed", authenticationRequired: true })]
    expect(recovery(transcriptFrom(source, 1, at, GATEWAY_NOW_MS))).toBe(true)
    source.messages.push(turn({ turnId: "later" }))
    expect(recovery(transcriptFrom(source, 2, at, GATEWAY_NOW_MS))).toBe(false)
    source.messages = [turn({ status: "failed", error: "OAuth session expired" })]
    expect(recovery(transcriptFrom(source, 3, at, GATEWAY_NOW_MS))).toBe(false)
  })

  it("offers Try again only for a refused turn its words alone can send again", () => {
    const source = view("auth")
    source.messages = [turn({ status: "failed", authenticationRequired: true })]
    expect(transcriptFrom(source, 1, at, GATEWAY_NOW_MS)?.authenticationRefusalText).toBe(
      "Chart the sales",
    )
    source.messages = [
      turn({
        status: "failed",
        authenticationRequired: true,
        files: [{ path: "/tmp/sales.csv" } as SessionMessage["files"][number]],
      }),
    ]
    expect(
      transcriptFrom(source, 2, at, GATEWAY_NOW_MS)?.authenticationRefusalText,
    ).toBeUndefined()
  })
})

it("shows auth recovery without duplicating its diagnostic and preserves unrelated notices", () => {
  const source = view("auth", {
    runtime: signInRuntime("claude"),
    messages: [
      turn({
        status: "failed",
        authenticationRequired: true,
        error: "Internal error: OAuth session expired",
        parts: [
          {
            ...textPart("Nessa declined a tool review.", 0),
            kind: "local_notice",
            noticeId: "review-1",
          },
        ],
      }),
    ],
  })
  const transcript = transcriptFrom(source, 1, at, GATEWAY_NOW_MS)
  expect(recovery(transcript)).toBe(true)
  expect(transcript.messages.flatMap((message) => message.parts)).toEqual([
    { kind: "text", text: "Chart the sales" },
    { kind: "text", text: "Nessa declined a tool review." },
  ])
  expect(transcript.messages[1]).toMatchObject({
    role: "agent",
    executionId: "e1",
    terminal: { status: "failed", error: "Internal error: OAuth session expired" },
  })
  expect(transcript.messages[1]).not.toHaveProperty("requiredWorkFailed")
})

it("keeps an independent failure beside authentication recovery", () => {
  const transcript = transcriptFrom(
    view("auth", {
      runtime: signInRuntime("claude"),
      messages: [
        turn({
          status: "failed",
          authenticationRequired: true,
          requiredWorkFailed: true,
          error: "The turn could not complete all required work.",
        }),
      ],
    }),
    1,
    at,
    GATEWAY_NOW_MS,
  )
  expect(recovery(transcript)).toBe(true)
  expect(transcript.messages[0]).toMatchObject({
    role: "user",
    executionId: "e1",
    requiredWorkFailed: true,
    terminal: {
      status: "failed",
      error: "The turn could not complete all required work.",
    },
  })
})

it("does not treat the required-work sentence as the independent failure", () => {
  const sentence = "The turn could not complete all required work."
  const transcript = transcriptFrom(
    view("auth", {
      runtime: signInRuntime("codex"),
      messages: [
        turn({
          status: "failed",
          authenticationRequired: true,
          error: sentence,
        }),
      ],
    }),
    1,
    at,
    GATEWAY_NOW_MS,
  )
  expect(recovery(transcript)).toBe(true)
  expect(transcript.messages[0]).toMatchObject({
    terminal: { status: "failed", error: sentence },
  })
  expect(transcript.messages[0]).not.toHaveProperty("requiredWorkFailed")
  const flagged = transcriptFrom(
    view("auth", {
      runtime: signInRuntime("codex"),
      messages: [
        turn({
          status: "failed",
          authenticationRequired: true,
          requiredWorkFailed: true,
          error: "storage write failed",
        }),
      ],
    }),
    2,
    at,
    GATEWAY_NOW_MS,
  )
  expect(flagged.messages[0]).toMatchObject({
    requiredWorkFailed: true,
    terminal: { status: "failed", error: "storage write failed" },
  })
})

it("keeps a Failed mark on an authentication refusal once another turn has followed", () => {
  const refusal = turn({
    status: "failed",
    authenticationRequired: true,
    error: "Internal error: OAuth session expired",
  })
  const followed = transcriptFrom(
    view("auth", {
      runtime: signInRuntime("claude"),
      messages: [
        refusal,
        turn({
          turnId: "later",
          userText: "Try again",
          status: "completed",
          parts: [textPart("Ready", 0)],
        }),
      ],
    }),
    1,
    at,
    GATEWAY_NOW_MS,
  )
  expect(recovery(followed)).toBe(false)
  expect(followed.messages[0]).toMatchObject({
    role: "user",
    terminal: { status: "failed", error: "Internal error: OAuth session expired" },
  })
  const waiting = view("auth", { runtime: signInRuntime("claude"), messages: [refusal] })
  waiting.pending = [
    {
      turnId: "retry",
      text: "Try again",
      attachments: [],
      files: [],
      mode: "queued",
    },
  ]
  const superseded = transcriptFrom(waiting, 2, at, GATEWAY_NOW_MS)
  expect(recovery(superseded)).toBe(false)
  expect(superseded.messages[0]).toMatchObject({
    role: "user",
    terminal: { status: "failed", error: "Internal error: OAuth session expired" },
  })
})

it("keeps an authentication failure when sign-in cannot render", () => {
  const refused = turn({
    status: "failed",
    authenticationRequired: true,
    error: "OAuth session expired",
  })
  const bare = turn({ status: "failed", authenticationRequired: true })
  const shown = (source: ReturnType<typeof view>) =>
    transcriptFrom(source, 1, at, GATEWAY_NOW_MS)
  for (const source of [
    view("auth", { messages: [refused] }),
    view("auth", { runtime: signInRuntime("opencode"), messages: [refused] }),
    view("auth", { runtime: signInRuntime("other"), messages: [refused] }),
    view("auth", { runtime: signInRuntime("Claude"), messages: [refused] }),
    view("auth", { runtime: signInRuntime(""), messages: [bare] }),
  ]) {
    const transcript = shown(source)
    expect(recovery(transcript)).toBe(true)
    expect(transcript.messages[0]).toMatchObject({
      role: "user",
      terminal: source.messages[0]?.error
        ? { status: "failed", error: "OAuth session expired" }
        : { status: "failed" },
    })
    if (!source.messages[0]?.error) {
      expect(transcript.messages[0]).not.toHaveProperty("terminal.error")
    }
  }
  for (const agent of ["claude", "codex"] as const) {
    const transcript = shown(
      view("auth", { runtime: signInRuntime(agent), messages: [refused] }),
    )
    expect(recovery(transcript)).toBe(true)
    expect(transcript.messages[0]).toMatchObject({
      executionId: "e1",
      terminal: { status: "failed", error: "OAuth session expired" },
    })
    expect(transcript.messages[0]).not.toHaveProperty("requiredWorkFailed")
  }
})

it("recovery follows the latest mapped input across pending and dispatched turns", () => {
  const refusal = turn({ status: "failed", authenticationRequired: true })
  const pending = {
    turnId: "retry",
    text: "Try again",
    attachments: [],
    files: [],
    mode: "queued" as const,
  }
  const source = view("auth", { messages: [refusal] })
  expect(recovery(transcriptFrom(source, 1, at, GATEWAY_NOW_MS))).toBe(true)
  source.pending = [{ ...pending, turnId: refusal.turnId }]
  expect(recovery(transcriptFrom(source, 2, at, GATEWAY_NOW_MS))).toBe(true)
  source.pending.push(pending)
  expect(recovery(transcriptFrom(source, 3, at, GATEWAY_NOW_MS))).toBe(false)
  source.messages.push(turn({ turnId: pending.turnId, status: "running" }))
  expect(recovery(transcriptFrom(source, 4, at, GATEWAY_NOW_MS))).toBe(false)
  source.pending = []
  source.messages[1] = turn({
    turnId: pending.turnId,
    status: "completed",
    parts: [textPart("Ready", 0)],
  })
  expect(recovery(transcriptFrom(source, 5, at, GATEWAY_NOW_MS))).toBe(false)
})

it("retains the chat's own Codex agent independently of catalogue fallback", () => {
  const source = view("auth")
  source.agent = "codex"
  source.model = "unknown-codex-model"
  source.messages = [turn({ status: "failed", authenticationRequired: true })]
  expect(runningModel(source, fixtureListing)).toBeUndefined()
  expect(transcriptFrom(source, 1, at, GATEWAY_NOW_MS).agent).toBe("codex")
})

function recovery(transcript: ReturnType<typeof transcriptFrom>) {
  return offersAuthenticationRecovery(
    transcript.authenticationRefusal,
    transcript.latestInputId,
    [],
  )
}

describe("a turn the gateway says ended", () => {
  it("keeps a failure with no reply on the input, status and diagnostic apart", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [turn({ status: "failed", error: "Provider connection lost" })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages).toHaveLength(1)
    expect(transcript.messages[0]).toMatchObject({
      role: "user",
      terminal: { status: "failed", error: "Provider connection lost" },
    })
    expect(messageText(transcript.messages[0]!)).toBe("Chart the sales")
  })

  it("keeps a cancellation on the reply and leaves the partial text as it arrived", () => {
    const transcript = transcriptFrom(
      view("c", {
        messages: [
          turn({
            status: "cancelled",
            error: "Stopped",
            parts: [textPart("Halfway", 0)],
          }),
        ],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.messages[0]).toMatchObject({ role: "user" })
    expect(transcript.messages[0]).not.toHaveProperty("terminal")
    expect(transcript.messages[1]).toMatchObject({
      role: "agent",
      terminal: { status: "cancelled", error: "Stopped" },
      parts: [{ kind: "text", text: "Halfway" }],
    })
  })

  it("omits a blank diagnostic and leaves a finished or still-running turn unmarked", () => {
    const unresolved = transcriptFrom(
      view("c", { messages: [turn({ status: "unresolved", error: "   " })] }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(unresolved.messages[0]).toMatchObject({
      terminal: { status: "unresolved" },
    })
    expect(unresolved.messages[0]).not.toHaveProperty("terminal.error")
    for (const status of ["queued", "running", "completed", "injected"] as const) {
      const transcript = transcriptFrom(
        view("c", { messages: [turn({ status, error: "should not show" })] }),
        1,
        at,
        GATEWAY_NOW_MS,
      )
      expect(
        transcript.messages.every(
          (message) => message.role === "note" || message.terminal === undefined,
        ),
      ).toBe(true)
    }
  })

  it("shows an OpenCode failure the gateway already reported", () => {
    const transcript = transcriptFrom(
      view("c", {
        runtime: {
          model: "x",
          provider: "x",
          workspace: "/",
          agent: "opencode",
          modelName: "x",
          contextWindowTokens: 1,
          reasoning: false,
        },
        messages: [turn({ status: "failed", error: "Provider connection lost" })],
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.agent).toBe("opencode")
    expect(transcript.messages[0]).toMatchObject({
      terminal: { status: "failed", error: "Provider connection lost" },
    })
  })
})

describe("questions and a withheld interaction", () => {
  const field = {
    key: "where",
    prompt: "Pick a place",
    multiSelect: false,
    freeText: false,
    required: true,
    options: [{ value: "here", label: "Here", description: "This machine" }],
  }

  const asked = (listed: SessionView) =>
    transcriptFrom(
      listed,
      1,
      at,
      GATEWAY_NOW_MS,
      [],
      listed.questions.map((entry) => ({
        state: "loaded" as const,
        entry,
        shown: shownQuestion(entry.questionSetId)!,
      })),
    )

  it("lists a question not read yet as loading, asking nothing, until it has been read", () => {
    const question = {
      turnId: "e1",
      questionId: "q1",
      message: "Where should this land?",
      questions: [field],
    }
    const listed = view("c", {
      messages: [turn({ status: "running" })],
      questions: [question],
    })
    const [entry] = listed.questions
    const waiting = {
      key: questionKey(question),
      executionId: "",
      questionId: "",
      message: "Where should this land?",
      questions: [],
    }
    expect(transcriptFrom(listed, 1, at, GATEWAY_NOW_MS).questions).toEqual([
      { ...waiting, loading: "reading" },
    ])
    expect(
      transcriptFrom(
        listed,
        1,
        at,
        GATEWAY_NOW_MS,
        [],
        [{ state: "failed", entry: entry!, error: null }],
      ).questions,
    ).toEqual([{ ...waiting, loading: "failed" }])
    expect(asked(listed).questions).toEqual([
      expect.objectContaining({ key: questionKey(question), questionId: "q1" }),
    ])
  })

  it("keeps a question that names an ask, and the gateway's notice in its own words", () => {
    const transcript = asked(
      view("c", {
        messages: [turn({ status: "running" })],
        questions: [
          {
            turnId: "e1",
            questionId: "q1",
            message: "Where should this land?",
            questions: [field],
          },
        ],
        interactionViewError: "A review was left out of this view.",
      }),
    )
    expect(transcript.questions).toEqual([
      {
        key: questionKey({ turnId: "e1", questionId: "q1" }),
        executionId: "e1",
        questionId: "q1",
        message: "Where should this land?",
        questions: [
          {
            key: "where",
            prompt: "Pick a place",
            multiSelect: false,
            freeText: false,
            required: true,
            options: [{ value: "here", label: "Here", description: "This machine" }],
          },
        ],
      },
    ])
    expect(transcript.interactionNotice).toBe("A review was left out of this view.")
  })

  it("skips a question, field, or option that names nothing, and a blank notice", () => {
    const transcript = asked(
      view("c", {
        messages: [turn({ status: "running" })],
        questions: [
          {
            turnId: "",
            questionId: "q0",
            message: "Missing an execution",
            questions: [field],
          },
          { turnId: "e1", questionId: "q1", message: "   ", questions: [field] },
          {
            turnId: "e1",
            questionId: "q2",
            message: "No usable field",
            questions: [
              { ...field, key: "" },
              { ...field, prompt: "  " },
              { ...field, options: [] },
            ],
          },
          {
            turnId: "e1",
            questionId: "q3",
            message: "Where should this land?",
            questions: [
              {
                ...field,
                options: [
                  { value: "", label: "Nowhere" },
                  { value: "here", label: "   " },
                  { value: "there", label: "There" },
                ],
              },
            ],
          },
        ],
        interactionViewError: "  ",
      }),
    )
    expect(transcript.questions).toEqual([
      {
        key: questionKey({ turnId: "e1", questionId: "q3" }),
        executionId: "e1",
        questionId: "q3",
        message: "Where should this land?",
        questions: [
          {
            key: "where",
            prompt: "Pick a place",
            multiSelect: false,
            freeText: false,
            required: true,
            options: [{ value: "there", label: "There" }],
          },
        ],
      },
    ])
    expect(transcript.interactionNotice).toBeUndefined()
  })
})

describe("a conversation view's lease", () => {
  it("is carried as where the agent runs, and is absent until one is recorded", () => {
    expect(transcriptFrom(view("c", {}), 1, at, GATEWAY_NOW_MS).lease).toBeUndefined()
    const transcript = transcriptFrom(
      view("c", {
        lease: {
          state: "ended",
          revision: 2,
          environment: "here",
          sandbox: "harness_default",
          cause: "closed",
          cleanup: "confirmed",
          droppedEvents: 0,
        },
      }),
      1,
      at,
      GATEWAY_NOW_MS,
    )
    expect(transcript.lease).toEqual({
      state: "ended",
      environment: "here",
      cause: "closed",
      refusal: undefined,
    })
  })
})

describe("user attachment references across conversation reads", () => {
  const image = { digest: "a".repeat(64), mediaType: "image/png" as const, size: 2048 }
  const file = { path: "/workspace/quarterly [report].csv" }
  for (const phase of ["committed", "pending", "restored"] as const) {
    for (const kind of ["image", "file", "mixed"] as const) {
      it(`keeps ${kind} metadata in ${phase} inputs without changing their owner`, () => {
        const attachments = kind === "file" ? [] : [image]
        const files = kind === "image" ? [] : [file]
        const wire = view("original", {
          messages:
            phase === "pending"
              ? []
              : [
                  turn({
                    userText: kind === "mixed" ? " Inspect `this`. " : "",
                    attachments,
                    files,
                  }),
                ],
          pending:
            phase === "pending"
              ? [
                  {
                    turnId: "e1",
                    mode: "queued",
                    text: kind === "mixed" ? " Inspect `this`. " : "",
                    attachments,
                    files,
                  },
                ]
              : [],
        })
        const read = phase === "restored" ? JSON.parse(JSON.stringify(wire)) : wire
        const transcript = transcriptFrom(read, 1, at, GATEWAY_NOW_MS)
        expect(transcript.sessionId).toBe("original")
        expect(transcript.messages[0]).toMatchObject({
          id: inputId("e1"),
          role: "user",
          parts: [
            { kind: "text", text: kind === "mixed" ? " Inspect `this`. " : "" },
            {
              kind: "attachments",
              content: [
                ...attachments.map((item) => ({ type: "image-reference", ...item })),
                ...files.map((item) => ({ type: "file-reference", ...item })),
              ],
            },
          ],
        })
        expect(wire.messages[0]?.attachments ?? wire.pending[0].attachments).toEqual(
          attachments,
        )
      })
    }
  }
})

it("omits an internal turn's empty input while retaining its assistant reply", () => {
  const transcript = transcriptFrom(
    view("c", {
      messages: [turn({ userText: "", parts: [textPart("Task finished.", 0)] })],
    }),
    1,
    at,
    100,
  )
  expect(transcript.messages.filter((message) => message.role === "user")).toEqual([])
  expect(
    transcript.messages.some(
      (message) =>
        message.role === "agent" &&
        message.parts.some(
          (part) => part.kind === "text" && part.text === "Task finished.",
        ),
    ),
  ).toBe(true)
})

describe("an agent's ask", () => {
  const plain = {
    askId: "0123456789abcdef0123456789abcdef",
    question: "Ship it today?",
    choices: [
      { label: "Ship", consequence: "It goes out today." },
      { label: "Wait", consequence: "It waits for Monday." },
    ],
    recommended: 0,
    reason: "Every check passed.",
    askedAtMs: 7,
  }

  it("reads as the workspace keeps it, with no part the agent left out", () => {
    const { askedAtMs: _, ...kept } = plain
    expect(askFrom(plain)).toStrictEqual(kept)
  })

  it("[REVIEW-010|unit|folder-goes-with-the-answer] keeps which choice picks a folder", () => {
    const choices = [
      { ...plain.choices[0]!, picks: "folder" as const },
      plain.choices[1]!,
    ]
    expect(askFrom({ ...plain, choices }).choices).toStrictEqual(choices)
  })

  it("keeps the summary, the auto-pick and each choice's details the agent gave", () => {
    const detailed = {
      ...plain,
      summary: "The Safari export fix.",
      autoPick: "allowed" as const,
      choices: [
        {
          ...plain.choices[0]!,
          undo: "easy" as const,
          effort: "small" as const,
          pros: ["Fixed today"],
          cons: [],
        },
        { ...plain.choices[1]!, undo: "no" as const, cons: ["Broken all weekend"] },
      ],
    }
    expect(askFrom(detailed)).toStrictEqual({
      askId: plain.askId,
      question: plain.question,
      choices: [
        { ...plain.choices[0], undo: "easy", effort: "small", pros: ["Fixed today"] },
        { ...plain.choices[1], undo: "no", cons: ["Broken all weekend"] },
      ],
      recommended: 0,
      reason: plain.reason,
      summary: "The Safari export fix.",
      autoPick: "allowed",
    })
  })
})
