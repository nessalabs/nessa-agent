import type { ComponentProps } from "react"
import { Provider } from "react-redux"
import { textContent, Transcript } from "../../conversation"
import { makeStore } from "../../store"

type Conversation = ComponentProps<typeof Transcript>["conversation"]

const commands = {
  short: ["npm test"],
  long: [
    "rsync --archive --delete --exclude node_modules ~/Projects/site/ backup@home.example:/volumes/site",
  ],
  two: ["npm test", "npm run lint"],
}

function missed(asked: readonly string[]): Conversation {
  return {
    id: "missed",
    title: "Missed",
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
      tools: asked.map((command, index) => ({
        turnId: "run",
        toolId: `call-${index}`,
        title: "Shell",
        kind: "execute",
        status: "failed",
        input: JSON.stringify({ command }),
        details: "",
      })),
    },
    turns: [
      {
        id: "run:user",
        from: "user",
        content: textContent("Check the project before I send it."),
        turnId: "run",
        receipt: "delivered",
      },
      {
        id: "run:assistant",
        from: "assistant",
        text: "",
        status: "completed",
        turnId: "run",
        parts: [
          ...asked.flatMap((_, index) => [
            {
              offset: index * 2,
              kind: "tool" as const,
              text: "",
              toolId: `call-${index}`,
              noticeId: "",
            },
            {
              offset: index * 2 + 1,
              kind: "local_notice" as const,
              noticeKind: "deadline" as const,
              toolId: "",
              noticeId: `notice-${index}`,
              text: "The question ran out of time.",
              skipped: { toolId: `call-${index}`, toolName: "Bash" },
            },
          ]),
          {
            offset: asked.length * 2,
            kind: "text" as const,
            toolId: "",
            noticeId: "",
            text: "I left the checks for later, because nobody answered.",
          },
        ],
      },
    ],
  } as unknown as Conversation
}

export function MissedPreview({ name }: { name: string }) {
  const asked = Object.hasOwn(commands, name)
    ? commands[name as keyof typeof commands]
    : commands.short
  return (
    <Provider store={makeStore()}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Transcript
          conversation={missed(asked)}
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
        />
      </div>
    </Provider>
  )
}
