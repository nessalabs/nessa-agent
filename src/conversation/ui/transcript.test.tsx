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
      executionId: "exec-1",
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
      executionId: "exec-1",
    },
    {
      id: "exec-2:user",
      from: "user",
      content: textContent("Second question"),
      executionId: "exec-2",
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
      executionId: "exec-2",
    },
    {
      id: "exec-3:user",
      from: "user",
      content: textContent("Third question"),
      executionId: "exec-3",
      receipt: "delivered",
    },
    {
      id: "exec-3:assistant",
      from: "assistant",
      text: "Streaming",
      parts: [{ offset: 0, kind: "text", text: "Streaming", toolId: "", noticeId: "" }],
      status: "streaming",
      executionId: "exec-3",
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
        executionId: "exec-3",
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
                    executionId: "left",
                    receipt: "delivered",
                    notSent: words === undefined ? {} : { words },
                  },
                  {
                    id: "left:assistant",
                    from: "assistant",
                    text: "",
                    parts: [],
                    status: "cancelled",
                    executionId: "left",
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
