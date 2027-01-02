// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../clock"
import {
  contentText,
  conversation,
  textContent,
  type Conversation,
  type MessageContent,
  type Turn,
} from "../model"

const replyRenders: string[] = []
const userContentRenders: string[] = []

vi.mock("@nessa-ui/react/reply-markdown", () => ({
  ReplyMarkdown: ({ children }: { children: string }) => {
    replyRenders.push(children)
    return <div>{children}</div>
  },
}))

vi.mock("./message-content", () => ({
  MessageContentView: ({ content }: { content: MessageContent }) => {
    const text = contentText(content)
    userContentRenders.push(text)
    return <div>{text}</div>
  },
}))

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

function makeTurns(): Turn[] {
  return [
    {
      id: "exec-1:user",
      from: "user",
      content: textContent("First question"),
      turnId: "exec-1",
      receipt: "delivered",
    },
    {
      id: "exec-1:assistant",
      from: "assistant",
      text: "First answer",
      parts: [
        { offset: 0, kind: "text", text: "First answer", toolId: "", noticeId: "" },
      ],
      status: "complete",
      turnId: "exec-1",
    },
    {
      id: "exec-2:user",
      from: "user",
      content: textContent("Second question"),
      turnId: "exec-2",
      receipt: "delivered",
    },
    {
      id: "exec-2:assistant",
      from: "assistant",
      text: "Second answer",
      parts: [
        { offset: 0, kind: "text", text: "Second answer", toolId: "", noticeId: "" },
      ],
      status: "complete",
      turnId: "exec-2",
    },
    {
      id: "exec-3:user",
      from: "user",
      content: textContent("Third question"),
      turnId: "exec-3",
      receipt: "delivered",
    },
    {
      id: "exec-3:assistant",
      from: "assistant",
      text: "Streaming",
      parts: [{ offset: 0, kind: "text", text: "Streaming", toolId: "", noticeId: "" }],
      status: "streaming",
      turnId: "exec-3",
    },
  ]
}

let container: HTMLDivElement
let root: Root
const previousResizeObserver = globalThis.ResizeObserver

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  replyRenders.length = 0
  userContentRenders.length = 0
  globalThis.ResizeObserver = TestResizeObserver as unknown as typeof ResizeObserver
  container = document.createElement("div")
  document.body.appendChild(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => {
    root.unmount()
  })
  container.remove()
  globalThis.ResizeObserver = previousResizeObserver
})

it("does not re-render historical turns when streaming a chunk or updating the draft", async () => {
  const onOpenPaste = vi.fn()
  const onOpenQuote = vi.fn()
  const onUsageLimitAutoContinue = vi.fn(async () => {})
  const turns = makeTurns()
  const initial: Conversation = {
    ...conversation("tab"),
    serverConversationId: "server",
    phase: "streaming",
    pending: "exec-3",
    turns,
  }

  const renderTranscript = async (value: Conversation) => {
    await React.act(async () => {
      root.render(
        <Provider store={store as never}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <Transcript
              conversation={value}
              ground="paper"
              animateMount={false}
              streamText
              emptyState={false}
              statusLabel=""
              gatewayAvailable
              onOpenPaste={onOpenPaste}
              onOpenQuote={onOpenQuote}
              onUsageLimitAutoContinue={onUsageLimitAutoContinue}
            />
          </ClockProvider>
        </Provider>,
      )
    })
  }

  await renderTranscript(initial)

  expect(userContentRenders).toEqual([
    "First question",
    "Second question",
    "Third question",
  ])
  expect(replyRenders).toEqual(["First answer", "Second answer", "Streaming"])

  replyRenders.length = 0
  userContentRenders.length = 0

  const streamed: Conversation = {
    ...initial,
    turns: [
      ...turns.slice(0, -1),
      {
        id: "exec-3:assistant",
        from: "assistant",
        text: "Streaming more text",
        parts: [
          {
            offset: 0,
            kind: "text",
            text: "Streaming more text",
            toolId: "",
            noticeId: "",
          },
        ],
        status: "streaming",
        turnId: "exec-3",
      },
    ],
  }
  await renderTranscript(streamed)

  expect(userContentRenders).toEqual([])
  expect(replyRenders).toEqual(["Streaming more text"])

  replyRenders.length = 0
  userContentRenders.length = 0

  const draftUpdated: Conversation = {
    ...streamed,
    draft: textContent("typing a follow-up"),
  }
  await renderTranscript(draftUpdated)

  expect(userContentRenders).toEqual([])
  expect(replyRenders).toEqual([])
})

it("[CHATCORE-005|test|taken-back] says a message waits, and gives it back until its model is asked for", async () => {
  const takenBack: string[] = []
  const show = (modelAsked?: Conversation["modelAsked"]) =>
    React.act(async () => {
      root.render(
        <Provider store={store as never}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <Transcript
              conversation={{
                ...conversation("tab"),
                modelAsked,
                turns: ["one", "two"].map((text) => ({
                  id: text,
                  from: "user" as const,
                  content: textContent(text),
                  receipt: "waiting" as const,
                })),
              }}
              ground="paper"
              animateMount={false}
              streamText
              emptyState={false}
              statusLabel=""
              gatewayAvailable
              onOpenPaste={() => {}}
              onOpenQuote={() => {}}
              onTakeBack={(turnId) => takenBack.push(turnId)}
            />
          </ClockProvider>
        </Provider>,
      )
    })
  const rows = () =>
    [...container.querySelectorAll("[data-message-waiting]")].map(
      (row) => row.textContent,
    )
  await show()
  expect(rows()).toEqual(["Waiting·Take back", "Waiting·Take back"])
  await React.act(async () =>
    container.querySelector<HTMLButtonElement>("[data-message-waiting] button")?.click(),
  )
  expect(takenBack).toEqual(["one"])
  const selection = { agent: "codex", modelId: "gpt-6-astra" }
  const attempt = { requestId: "r", method: "switchAgent" as const }
  await show({ request: { selection, attempt }, state: "asking" })
  expect(rows()).toEqual(["Switching model", "Waiting·Take back"])
})

it("[TURN-019|test|panel-says-not-sent] says a message left behind was not sent, and sends its words again", async () => {
  const sentAgain: string[] = []
  const show = (words: string | undefined) =>
    React.act(async () => {
      root.render(
        <Provider store={store as never}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <Transcript
              conversation={{
                ...conversation("tab"),
                turns: [
                  {
                    id: "left:user",
                    from: "user",
                    content: textContent("Plot May"),
                    turnId: "left",
                    receipt: "delivered",
                    notSent: words === undefined ? {} : { words },
                  },
                  {
                    id: "left:assistant",
                    from: "assistant",
                    text: "",
                    parts: [],
                    status: "cancelled",
                    turnId: "left",
                  },
                ],
              }}
              ground="paper"
              animateMount={false}
              streamText
              emptyState={false}
              statusLabel=""
              gatewayAvailable
              onOpenPaste={() => {}}
              onOpenQuote={() => {}}
              onSendAgain={(text) => sentAgain.push(text)}
            />
          </ClockProvider>
        </Provider>,
      )
    })
  const row = () => container.querySelector("[data-message-not-sent]")
  await show("Plot May")
  expect(row()?.textContent).toBe("Not sent·Send again")
  expect(container.textContent).not.toMatch(/Cancelled|Seen/)
  await React.act(async () => row()?.querySelector("button")?.click())
  expect(sentAgain).toEqual(["Plot May"])
  await show(undefined)
  expect(row()?.textContent).toBe("Not sent")
})

it("[PANELASK-010|test|asks-again-as-the-person] offers one Ask again for every question the newest turn missed", async () => {
  const sentAgain: string[] = []
  const chat = conversation("tab")
  const missed = (turnId: string, commands: readonly string[]) => ({
    tools: commands.map((command, index) => ({
      turnId,
      toolId: `${index}`,
      title: "Shell",
      kind: "execute",
      status: "failed",
      input: JSON.stringify({ command }),
      details: "",
    })),
    turn: {
      id: `${turnId}:assistant`,
      from: "assistant" as const,
      text: "",
      status: "completed" as const,
      turnId,
      parts: commands.map((_, index) => ({
        offset: index,
        kind: "local_notice" as const,
        noticeKind: "deadline" as const,
        toolId: "",
        noticeId: `${turnId}:${index}`,
        text: "Ran out of time",
        skipped: { toolId: `${index}`, toolName: "Bash" },
      })),
    },
  })
  const older = missed("older", ["rm -rf /"])
  const newest = missed("newest", ["npm test", "npm run lint"])
  const show = (
    ownerAsked: boolean,
    turns: readonly Turn[] = [older.turn, newest.turn],
  ) =>
    React.act(async () =>
      root.render(
        <Provider store={store as never}>
          <ClockProvider now={() => 0} elapsed={() => 0}>
            <Transcript
              conversation={{
                ...chat,
                turns: [...turns],
                remote: {
                  permissions: [],
                  reviewsWaiting: [],
                  questions: [],
                  questionsWaiting: [],
                  tools: [...older.tools, ...newest.tools],
                } as never,
              }}
              ground="paper"
              animateMount={false}
              streamText
              emptyState={false}
              statusLabel=""
              gatewayAvailable
              onOpenPaste={() => {}}
              onOpenQuote={() => {}}
              ownerAsked={ownerAsked}
              onSendAgain={(text) => sentAgain.push(text)}
            />
          </ClockProvider>
        </Provider>,
      ),
    )
  const lines = () =>
    [...container.querySelectorAll("[data-skipped-question]")].map(
      (line) => line.textContent,
    )
  await show(false)
  expect(lines()).toEqual([
    "Not answered: rm -rf /",
    "Not answered: npm test",
    "Not answered: npm run lint·Ask again",
  ])
  await React.act(async () =>
    container.querySelector<HTMLElement>("[data-skipped-question] button")?.click(),
  )
  expect(sentAgain).toEqual([
    "I missed these questions:\n- Run this command? npm test\n- Run this command? npm run lint\nPlease ask me again.",
  ])
  await show(true)
  expect(container.querySelector("[data-skipped-question] button")).toBeNull()
  await show(false, [
    {
      id: "again:user",
      from: "user",
      content: textContent("Please ask me again."),
      turnId: "again",
      receipt: "delivered",
      steeringTarget: "newest",
      steeringOffset: 2,
    },
    {
      ...newest.turn,
      parts: [
        ...newest.turn.parts,
        { offset: 2, kind: "text", toolId: "", noticeId: "", text: "Both passed." },
      ],
    },
  ])
  expect(container.textContent).toContain("Both passed.")
  expect(lines()).toEqual(["Not answered: npm test", "Not answered: npm run lint"])
})
