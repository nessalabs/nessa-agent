import type { ComponentProps } from "react"
import { Provider } from "react-redux"
import { Transcript, writtenContent } from "../../conversation"
import { makeStore } from "../../store"

type Conversation = ComponentProps<typeof Transcript>["conversation"]

type Chat = {
  asked: string
  answered: string
  running: boolean
  shows: Record<string, unknown>
  tools?: readonly Record<string, unknown>[]
  worked?: readonly { kind: string; text?: string; toolId?: string }[]
  onReply?: ComponentProps<typeof Transcript>["onReply"]
}

const chat = ({
  asked,
  answered,
  running,
  shows,
  tools = [],
  worked = [],
}: Chat): Conversation =>
  ({
    id: "preview",
    serverConversationId: "preview",
    title: "Preview",
    phase: "idle",
    draft: [],
    remote: {
      transcriptState: "complete",
      queueComplete: true,
      truncated: false,
      lifecycle: { phase: "attached" },
      pending: [],
      artifacts: [],
      notes: [],
      permissions: [],
      reviewsWaiting: [],
      questions: [],
      questionsWaiting: [],
      tools,
    },
    turns: [
      {
        id: "run:user",
        from: "user",
        content: writtenContent(asked),
        turnId: "run",
        receipt: "delivered",
      },
      {
        id: "run:assistant",
        from: "assistant",
        text: answered,
        status: running ? "running" : "completed",
        turnId: "run",
        ...shows,
        parts: [...worked, { kind: "text", text: answered }].map((part, offset) => ({
          offset,
          toolId: "",
          noticeId: "",
          text: "",
          ...part,
        })),
      },
    ],
  }) as unknown as Conversation

export function ChatPreview(props: Chat) {
  return (
    <Provider store={makeStore()}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Transcript
          conversation={chat(props)}
          ground="ink"
          animateMount={false}
          streamText={false}
          emptyState={false}
          statusLabel=""
          gatewayAvailable
          agentName="Claude"
          onOpenPaste={() => {}}
          onOpenQuote={() => {}}
          onSendAgain={() => {}}
          onReply={props.onReply}
        />
      </div>
    </Provider>
  )
}
