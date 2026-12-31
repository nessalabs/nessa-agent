// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { textContent, type AgentFeatures, type Conversation } from "../model"
import { ClockProvider } from "../../clock"
import { Transcript } from "./transcript"

class TestResizeObserver {
  observe() {}
  disconnect() {}
}

const store = {
  dispatch: vi.fn(),
  getState: () => ({}),
  subscribe: () => () => {},
  replaceReducer: vi.fn(),
}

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

function workingConversation(id: string): Conversation {
  return {
    id,
    title: "Activity",
    phase: "streaming",
    pending: "submission",
    draft: [],
    turns: [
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
        text: "",
        status: "running",
        parts: [
          { offset: 0, kind: "thought", text: "First thought", toolId: "", noticeId: "" },
          { offset: 1, kind: "tool", text: "", toolId: "one", noticeId: "" },
          {
            offset: 2,
            kind: "thought",
            text: "Second thought",
            toolId: "",
            noticeId: "",
          },
          { offset: 3, kind: "tool", text: "", toolId: "two", noticeId: "" },
        ],
      },
    ],
    remote: {
      artifacts: [],
      notes: [],
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [
        {
          id: "ask",
          name: "Provider asks",
          description: "Provider asks where required.",
        },
      ],
      questions: [],
      running: true,
      reviewsWaiting: [],
      questionsWaiting: [],
      permissions: [
        {
          reviewId: "0".repeat(32),
          turnId: "run",
          permissionId: "permission",
          toolId: "two",
          title: "Approve shell",
          toolName: "Shell",
          argumentsJson: "{}",
          origin: { kind: "harness" },
          ask: "tool",
          options: [
            { id: "allow", label: "Allow", effect: "allow" as const, remembers: false },
          ],
        },
      ],
      tools: [
        {
          turnId: "run",
          toolId: "one",
          title: "Search",
          kind: "search",
          status: "failed",
          input: "needle",
          details: "No matches",
        },
        {
          turnId: "run",
          toolId: "two",
          title: "Read",
          kind: "read",
          status: "running",
          input: "README.md",
          details: "Project notes",
        },
      ],
      pending: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: true,
        agentFeatures,
      },
      lifecycle: { phase: "attached" },
      queueComplete: false,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

const settled = (value: Conversation): Conversation => ({
  ...value,
  phase: "idle",
  turns: value.turns.map((turn) =>
    turn.from === "assistant" ? { ...turn, status: "completed" } : turn,
  ),
  remote: value.remote
    ? {
        ...value.remote,
        running: false,
        permissions: [],
        tools: value.remote.tools.map((tool) => ({
          ...tool,
          status: tool.status === "running" ? "completed" : tool.status,
        })),
      }
    : undefined,
})

const withoutActivity = (value: Conversation): Conversation => ({
  ...value,
  phase: "idle",
  turns: value.turns.map((turn) =>
    turn.from === "assistant"
      ? { ...turn, status: "completed", text: "Done", parts: [] }
      : turn,
  ),
  remote: value.remote ? { ...value.remote, running: false, tools: [] } : undefined,
})

function terminalConversation(
  status: "completed" | "failed" | "cancelled",
  parts: Extract<Conversation["turns"][number], { from: "assistant" }>["parts"],
  tools: NonNullable<Conversation["remote"]>["tools"] = [],
): Conversation {
  return {
    id: "terminal",
    title: "Terminal",
    phase: "thinking",
    pending: "submission",
    draft: [],
    turns: [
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
        text: parts
          .filter((part) => part.kind === "text")
          .map((part) => part.text)
          .join(""),
        status,
        parts,
      },
    ],
    remote: {
      artifacts: [],
      notes: [],
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [
        {
          id: "ask",
          name: "Provider asks",
          description: "Provider asks where required.",
        },
      ],
      questions: [],
      running: false,
      reviewsWaiting: [],
      questionsWaiting: [],
      permissions: [],
      tools,
      pending: [],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: true,
        agentFeatures,
      },
      lifecycle: { phase: "attached" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

function queuedConversation(): Conversation {
  return {
    id: "queued",
    title: "Queued",
    phase: "starting",
    pending: "submission",
    draft: [],
    turns: [
      {
        id: "queued-user",
        from: "user",
        turnId: "queued-run",
        receipt: "queued",
        content: textContent("Queued prompt"),
      },
    ],
    remote: {
      artifacts: [],
      notes: [],
      agent: "claude",
      model: "claude-sonnet-5",
      approvalMode: "ask",
      approvalModes: [
        {
          id: "ask",
          name: "Provider asks",
          description: "Provider asks where required.",
        },
      ],
      questions: [],
      running: false,
      reviewsWaiting: [],
      questionsWaiting: [],
      permissions: [],
      tools: [],
      pending: [
        {
          turnId: "queued-run",
          text: "Queued prompt",
          attachments: [],
          mode: "queued",
        },
      ],
      capabilities: {
        queue: true,
        steer: true,
        resume: true,
        permissions: true,
        imageInput: true,
        agentFeatures,
      },
      lifecycle: { phase: "starting" },
      queueComplete: true,
      transcriptState: "complete",
      truncated: false,
    },
  }
}

let container: HTMLDivElement
let root: Root
let time = 1_000

async function render(conversation: Conversation) {
  await React.act(async () => {
    root.render(
      <Provider store={store as never}>
        <ClockProvider now={() => time} elapsed={() => time}>
          <Transcript
            conversation={conversation}
            ground="paper"
            animateMount={false}
            streamText={false}
            emptyState={false}
            statusLabel="Ready"
            gatewayAvailable
            onOpenPaste={vi.fn()}
            onOpenQuote={() => {}}
          />
        </ClockProvider>
      </Provider>,
    )
  })
}

async function click(button: Element) {
  await React.act(async () => {
    button.dispatchEvent(new MouseEvent("click", { bubbles: true }))
  })
}

async function waitForText(text: string) {
  const deadline = Date.now() + 2_000
  while (!document.body.textContent?.includes(text) && Date.now() < deadline) {
    await React.act(async () => new Promise((resolve) => setTimeout(resolve, 10)))
  }
  expect(document.body.textContent).toContain(text)
}

function requiredElement(parent: ParentNode, selector: string) {
  const element = parent.querySelector(selector)
  expect(element).not.toBeNull()
  if (!element) throw new Error(`Missing test element: ${selector}`)
  return element
}

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  globalThis.ResizeObserver = TestResizeObserver as unknown as typeof ResizeObserver
  window.matchMedia = vi.fn().mockReturnValue({
    matches: false,
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
  })
  Element.prototype.animate = vi.fn(() => ({ cancel: vi.fn() })) as never
  time = 1_000
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
  vi.useRealTimers()
})

it("shows queued input before an assistant row without inventing activity or duplicating it later", async () => {
  const queued = queuedConversation()
  for (let snapshot = 0; snapshot < 2; snapshot++)
    await render({ ...queued, revision: String(snapshot) })

  let sent = container.querySelectorAll('[data-slot="chat-message"][data-tone="sent"]')
  expect(sent).toHaveLength(1)
  expect(sent.item(0).textContent).toContain("Queued prompt")
  expect(sent.item(0).textContent).toContain("Queued")
  expect(container.querySelector('[aria-label="Nessa is typing"]')).toBeNull()
  expect(container.querySelector('[data-slot="agent-activity"]')).toBeNull()

  const completed: Conversation = {
    id: queued.id,
    title: queued.title,
    phase: "idle",
    draft: [],
    turns: [
      {
        id: "queued-user",
        from: "user",
        turnId: "queued-run",
        receipt: "delivered",
        content: textContent("Queued prompt"),
      },
      {
        id: "assistant",
        from: "assistant",
        turnId: "queued-run",
        text: "Done",
        status: "completed",
        parts: [{ offset: 0, kind: "text", text: "Done", toolId: "", noticeId: "" }],
      },
    ],
    remote: queued.remote
      ? {
          ...queued.remote,
          running: false,
          pending: [],
          lifecycle: { phase: "attached" },
        }
      : undefined,
  }
  await render(completed)

  sent = container.querySelectorAll('[data-slot="chat-message"][data-tone="sent"]')
  expect(sent).toHaveLength(1)
  expect(sent.item(0).textContent).toContain("Queued prompt")
  expect(container.textContent).toContain("Done")

  await render({
    ...completed,
    phase: "thinking",
    pending: "submission",
    turns: [
      ...completed.turns,
      {
        id: "follow-up",
        from: "user",
        turnId: "follow-up-run",
        receipt: "queued",
        content: textContent("Queued follow-up"),
      },
    ],
    remote: completed.remote
      ? {
          ...completed.remote,
          pending: [
            {
              turnId: "follow-up-run",
              text: "Queued follow-up",
              attachments: [],
              mode: "queued",
            },
          ],
        }
      : undefined,
  })

  const messages = [
    ...container.querySelectorAll<HTMLElement>('[data-slot="chat-message"]'),
  ]
  expect(messages.map((message) => message.dataset.tone)).toEqual([
    "sent",
    "received",
    "sent",
  ])
  expect(messages.at(-1)?.textContent).toContain("Queued follow-up")
  expect(messages.at(-1)?.textContent).toContain("Queued")
  expect(container.querySelector('[aria-label="Nessa is typing"]')).toBeNull()
  expect(container.querySelector('[data-slot="agent-activity"]')).toBeNull()
})

const unasked = (conversation: Conversation): Conversation => ({
  ...conversation,
  remote: conversation.remote ? { ...conversation.remote, permissions: [] } : undefined,
})

it("[PANELSEND-006|ui|dots-say-it-works] shows only the dots while an answer works, and leaves the permission question to the composer", async () => {
  await render(workingConversation("first"))
  expect(container.textContent).not.toContain("Approve shell")
  await render(unasked(workingConversation("first")))

  expect(container.querySelector('[data-slot="agent-activity"]')).toBeNull()
  expect(container.querySelectorAll('[aria-label="Nessa is typing"]')).toHaveLength(1)
  expect(container.textContent).not.toContain("Running")
  expect(container.textContent).not.toContain("Approve shell")
})

it("opens a finished turn's working in order, and clears a stale or foreign selection", async () => {
  const conversation = settled(workingConversation("first"))
  await render(conversation)

  const activities = container.querySelectorAll('[data-slot="agent-activity"]')
  expect(activities).toHaveLength(1)
  const trigger = requiredElement(activities.item(0), "button")
  expect(trigger.textContent).toBe("Ran 2 tools · 1 read")

  await click(trigger)
  await waitForText("First thought")
  expect(document.body.textContent).toContain("Second thought")
  expect(document.body.textContent).toContain("Search")
  expect(document.body.textContent).toContain("Read")

  const failedTool = [...document.body.querySelectorAll('[data-slot="tool-call"]')].find(
    (row) => row.textContent?.includes("Search"),
  )
  expect(failedTool).toBeDefined()
  if (!failedTool) throw new Error("Missing failed tool row")
  await click(requiredElement(failedTool, "button"))
  expect(document.body.textContent).toContain("needle")
  expect(document.body.textContent).toContain("No matches")

  await render(settled(workingConversation("second")))
  expect(document.body.querySelector('[aria-label="Agent working"]')).toBeNull()

  await render(conversation)
  await click(requiredElement(container, '[data-slot="agent-activity"] button'))
  await waitForText("First thought")
  await render(withoutActivity(conversation))
  await React.act(async () => {})
  expect(document.body.querySelector('[aria-label="Agent working"]')).toBeNull()
})

it.each([
  ["failed", "failed"],
  ["cancelled", "Cancelled"],
] as const)(
  "renders one accessible %s notice for a terminal turn with no text",
  async (status, label) => {
    await render(terminalConversation(status, []))
    const notices = container.querySelectorAll(
      '[data-slot="transcript-divider"][role="status"]',
    )
    expect(notices).toHaveLength(1)
    expect(notices.item(0).textContent).toBe(label)
    expect(container.querySelector('[aria-label="Nessa is typing"]')).toBeNull()
  },
)

it("renders one terminal notice beside a tools-only turn", async () => {
  await render(
    terminalConversation(
      "failed",
      [{ offset: 0, kind: "tool", text: "", toolId: "shell", noticeId: "" }],
      [
        {
          turnId: "run",
          toolId: "shell",
          title: "Shell",
          kind: "execute",
          status: "failed",
          input: "false",
          details: "exit 1",
        },
      ],
    ),
  )
  expect(container.querySelectorAll('[data-slot="agent-activity"]')).toHaveLength(1)
  expect(
    container.querySelectorAll('[data-slot="transcript-divider"][role="status"]'),
  ).toHaveLength(1)
  expect(
    requiredElement(container, '[data-slot="transcript-divider"][role="status"]')
      .textContent,
  ).toBe("failed")
})

it("renders a local decline once without implying terminal failure or ongoing typing", async () => {
  const notice = "Nessa declined a tool review because that tool is not reviewable here."
  await render(
    terminalConversation("completed", [
      { offset: 0, kind: "local_notice", text: notice, toolId: "", noticeId: "1" },
    ]),
  )
  const statuses = container.querySelectorAll('p[role="status"]')
  expect(statuses).toHaveLength(1)
  expect(statuses.item(0).textContent).toBe(notice)
  expect(container.querySelector('[aria-label="Nessa is typing"]')).toBeNull()
  expect(container.textContent).not.toContain("failed")
})

it("keeps work and distinct local declines ordered across updates and repeated renders", async () => {
  const conversation = (firstNotice: string, revision: string) => ({
    ...terminalConversation(
      "completed",
      [
        {
          offset: 0,
          kind: "thought" as const,
          text: "Before",
          toolId: "",
          noticeId: "",
        },
        { offset: 1, kind: "tool" as const, text: "", toolId: "one", noticeId: "" },
        {
          offset: 2,
          kind: "local_notice" as const,
          text: firstNotice,
          toolId: "",
          noticeId: "1",
        },
        {
          offset: 3,
          kind: "thought" as const,
          text: "After",
          toolId: "",
          noticeId: "",
        },
        { offset: 4, kind: "tool" as const, text: "", toolId: "two", noticeId: "" },
        {
          offset: 5,
          kind: "local_notice" as const,
          text: "Nessa declined the same review again.",
          toolId: "",
          noticeId: "2",
        },
      ],
      ["one", "two"].map((toolId) => ({
        turnId: "run",
        toolId,
        title: toolId === "one" ? "Read" : "Shell",
        kind: "execute",
        status: "completed",
        input: "{}",
        details: "done",
      })),
    ),
    revision,
  })
  const selected =
    "Nessa declined the review. Nessa has not confirmed sending the response."
  const confirmed = "Nessa declined the review."

  for (let renderCount = 0; renderCount < 3; renderCount++) {
    await render(conversation(selected, `selected-${renderCount}`))
    const siblings = container.querySelectorAll(
      '[data-slot="agent-activity"], p[role="status"]',
    )
    expect([...siblings].map((element) => element.textContent)).toEqual([
      "Ran 1 tool",
      selected,
      "Ran 1 tool",
      "Nessa declined the same review again.",
    ])
  }

  await render(conversation(confirmed, "confirmed"))
  const siblings = container.querySelectorAll(
    '[data-slot="agent-activity"], p[role="status"]',
  )
  expect([...siblings].map((element) => element.textContent)).toEqual([
    "Ran 1 tool",
    confirmed,
    "Ran 1 tool",
    "Nessa declined the same review again.",
  ])
  expect(container.textContent).not.toContain(selected)
  expect(container.querySelectorAll('p[role="status"]')).toHaveLength(2)
})

it("renders one terminal notice across multiple text rows and repeated renders", async () => {
  const conversation = terminalConversation("failed", [
    {
      offset: 0,
      kind: "text",
      text: "First.",
      messageId: "first",
      toolId: "",
      noticeId: "",
    },
    {
      offset: 1,
      kind: "text",
      text: "Second.",
      messageId: "second",
      toolId: "",
      noticeId: "",
    },
  ])
  for (let renderCount = 0; renderCount < 3; renderCount++) {
    await render({ ...conversation, revision: String(renderCount) })
    const notices = container.querySelectorAll(
      '[data-slot="transcript-divider"][role="status"]',
    )
    expect(notices).toHaveLength(1)
    expect(notices.item(0).textContent).toBe("failed")
  }
  expect(container.textContent).toContain("Second.")
  expect(container.textContent).not.toContain("First.")
  expect(container.querySelectorAll('[data-slot="agent-activity"]')).toHaveLength(1)
})

it("replaces only the typed authentication error divider with provider sign-in", async () => {
  const value = settled(workingConversation("auth"))
  const typed = {
    ...value,
    remote: value.remote
      ? {
          ...value.remote,
          latestInputId: "run",
          runtime: {
            agent: "claude",
            provider: "anthropic",
            model: "claude-opus-5",
            modelName: "Claude",
            workspace: "/tmp",
            contextWindowTokens: 200000,
            reasoning: true,
          },
        }
      : undefined,
    turns: value.turns.map((turn) =>
      turn.from === "assistant"
        ? { ...turn, status: "failed", authenticationRequired: true }
        : turn,
    ),
  }
  await render(typed)
  expect(container.querySelector(".provider-sign-in")?.textContent).toContain(
    "Your Claude login expired",
  )
  expect(container.querySelector("[data-slot=transcript-divider]")).toBeNull()
  expect(container.querySelectorAll(".provider-sign-in")).toHaveLength(1)
  for (const status of ["queued", "running"] as const) {
    await render({
      ...typed,
      remote: typed.remote
        ? { ...typed.remote, latestInputId: "new-attempt" }
        : undefined,
      turns: [
        ...typed.turns,
        {
          id: "new-user",
          from: "user",
          turnId: "new-attempt",
          receipt: status === "queued" ? "queued" : "delivered",
          content: textContent("Try again"),
        },
      ],
    })
    expect(container.querySelector(".provider-sign-in")).toBeNull()
    expect(
      container.querySelector("[data-slot=transcript-divider]")?.textContent,
    ).toContain("failed")
  }
  await render({
    ...typed,
    turns: typed.turns.map((turn) =>
      turn.from === "assistant" ? { ...turn, authenticationRequired: false } : turn,
    ),
  })
  expect(container.querySelector(".provider-sign-in")).toBeNull()
  expect(container.textContent).toContain("failed")
})

it("keeps an independent error beside authentication recovery", async () => {
  const value = settled(workingConversation("auth-independent"))
  await render({
    ...value,
    remote: value.remote
      ? {
          ...value.remote,
          latestInputId: "run",
          runtime: {
            agent: "claude",
            provider: "anthropic",
            model: "claude-opus-5",
            modelName: "Claude",
            workspace: "/tmp",
            contextWindowTokens: 200000,
            reasoning: true,
          },
        }
      : undefined,
    turns: value.turns.map((turn) =>
      turn.from === "assistant"
        ? {
            ...turn,
            status: "The turn could not complete all required work.",
            authenticationRequired: true,
            requiredWorkFailed: true,
          }
        : turn,
    ),
  })
  expect(container.querySelector(".provider-sign-in")).not.toBeNull()
  expect(container.textContent).toContain(
    "The turn could not complete all required work.",
  )
})

it("hides an authentication diagnostic beside sign-in unless required work failed", async () => {
  const value = settled(workingConversation("auth-diagnostic"))
  await render({
    ...value,
    remote: value.remote
      ? {
          ...value.remote,
          latestInputId: "run",
          runtime: {
            agent: "claude",
            provider: "anthropic",
            model: "claude-opus-5",
            modelName: "Claude",
            workspace: "/tmp",
            contextWindowTokens: 200000,
            reasoning: true,
          },
        }
      : undefined,
    turns: value.turns.map((turn) =>
      turn.from === "assistant"
        ? {
            ...turn,
            status: "Internal error: OAuth session expired",
            authenticationRequired: true,
          }
        : turn,
    ),
  })
  expect(container.querySelector(".provider-sign-in")).not.toBeNull()
  expect(container.textContent).not.toContain("Internal error: OAuth session expired")
  expect(container.querySelector("[data-slot=transcript-divider]")).toBeNull()
})

it.each([
  ["a tool runs after some text", ["text", "tool"], 1],
  ["a tool runs after text, a tool and text", ["text", "tool", "text", "tool"], 1],
  ["a thought follows some text", ["text", "thought"], 1],
  ["a notice follows a tool", ["text", "tool", "notice"], 1],
  ["text is being written", ["tool", "text"], 0],
] as const)(
  "[PANELSEND-006|ui|dots-say-it-works] the dots are right when %s, also beside an unrelated error",
  async (_, kinds, dots) => {
    const chat = unasked(workingConversation("first"))
    const turns = chat.turns.map((turn) =>
      turn.from === "assistant"
        ? {
            ...turn,
            text: "Looking.",
            parts: kinds.map((kind, offset) => ({
              offset,
              kind,
              text: kind === "tool" || kind === "notice" ? "" : "Looking.",
              toolId: kind === "tool" ? (offset > 1 ? "two" : "one") : "",
              noticeId: "",
            })),
          }
        : turn,
    )
    for (const error of [undefined, "Message is too long"]) {
      await render({
        ...chat,
        turns,
        error,
        remote: { ...chat.remote, running: true },
      } as Conversation)
      expect(container.querySelectorAll('[aria-label="Nessa is typing"]')).toHaveLength(
        dots,
      )
    }
  },
)

it.each([
  ["idle", "a message that was not sent"],
  ["starting", "an agent that starts"],
] as const)(
  "[PANELSEND-006|ui|dots-say-it-works] no dots while %s, for %s",
  async (phase, _) => {
    const chat = unasked(workingConversation("first"))
    const unanswered = chat.turns.filter((turn) => turn.from === "user")
    await render({ ...chat, phase, turns: unanswered } as Conversation)
    expect(container.querySelector('[aria-label="Nessa is typing"]')).toBeNull()
  },
)

it.each([
  [
    "a permission",
    { reviewsWaiting: [{ reviewId: "r", toolName: "Bash", failed: false }] },
  ],
  [
    "a question",
    { questionsWaiting: [{ questionSetId: "q", message: "Which?", failed: false }] },
  ],
])(
  "[PANELASK-014|test|nothing-runs-while-it-waits] %s that waits is said once, and nothing looks at work",
  async (_, waiting) => {
    const working = {
      ...unasked(workingConversation("waits")),
      phase: "thinking" as const,
      pending: "run",
    }
    const remote = working.remote
    if (!remote) throw new Error("The conversation has no view")
    await render(working)
    expect(container.querySelector("[data-slot=chat-typing-indicator]")).not.toBeNull()
    await render({ ...working, remote: { ...remote, ...waiting } })
    expect(container.textContent).toContain("Waiting for your answer")
    expect(container.querySelector("[data-slot=chat-typing-indicator]")).toBeNull()
    expect(container.textContent).not.toContain("Running")
    await render(working)
    expect(container.textContent).not.toContain("Waiting for your answer")
  },
)

it("[PANELASK-016|test|card-in-the-chat] an answered question is a card where it was answered, with every option and the picked one", async () => {
  const option = (label: string) => ({ value: label.toLowerCase(), label })
  await render(
    terminalConversation("completed", [
      {
        offset: 0,
        kind: "local_notice",
        noticeKind: "question",
        noticeId: "7",
        toolId: "",
        text: "Which day?\nSunday",
        answered: {
          message: "Which day?",
          questions: [
            {
              key: "day",
              prompt: "Which day?",
              options: [option("Saturday"), option("Sunday")],
            },
          ],
          choices: [{ key: "day", values: ["sunday"] }],
        },
      },
      { offset: 1, kind: "text", noticeId: "", toolId: "", text: "Sunday it is." },
    ]),
  )
  const card = container.querySelector("[data-answered-question]")
  expect(
    [...(card?.querySelectorAll("li") ?? [])].map((each) => each.textContent),
  ).toEqual(["Saturday", "Sunday, picked"])
  expect(container.textContent?.match(/Which day\?/g)).toHaveLength(1)
  expect(container.textContent).toContain("Sunday it is.")
})
