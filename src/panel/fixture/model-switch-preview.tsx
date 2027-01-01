import type { ComponentProps } from "react"
import { Provider } from "react-redux"
import {
  ConversationNotification,
  PendingModelSwitch,
  textContent,
  Transcript,
} from "../../conversation"
import { makeStore } from "../../store"

type Conversation = ComponentProps<typeof Transcript>["conversation"]
type Turn = Conversation["turns"][number]

const picked = { agent: "codex", modelId: "gpt-6-astra" }

const waits = (id: string, text: string, isPick?: true): Turn => ({
  id,
  from: "user",
  content: textContent(text),
  receipt: "waiting",
  model: { selection: picked, ...(isPick ? { isPick } : {}) },
})

const running: Turn[] = [
  {
    id: "run:user",
    from: "user",
    content: textContent("List what the build made."),
    turnId: "run",
    receipt: "delivered",
  },
  {
    id: "run:assistant",
    from: "assistant",
    text: "I am looking through the build folder.",
    parts: [
      {
        offset: 0,
        kind: "text",
        toolId: "",
        noticeId: "",
        text: "I am looking through the build folder.",
      },
    ],
    status: "completed",
    turnId: "run",
  },
]

const waiting = [
  waits("first", "Then say which files are new.", true),
  waits("second", "And how large each one is."),
]

const states: Record<
  string,
  Pick<Conversation, "turns" | "stagedModel" | "modelAsked">
> = {
  picked: { turns: running, stagedModel: picked },
  waiting: { turns: [...running, ...waiting], stagedModel: picked },
  switching: {
    turns: [...running, ...waiting],
    stagedModel: picked,
    modelAsked: {
      request: {
        selection: picked,
        attempt: { requestId: "switch", method: "switchAgent" },
      },
      state: "asking",
    },
  },
  refused: {
    turns: [
      ...running,
      {
        id: "first",
        from: "user",
        content: textContent("Then say which files are new."),
        receipt: "failed",
        error: "This model isn’t available. Choose another model.",
        model: { selection: picked },
      },
    ],
  },
}

export function ModelSwitchPreview({ name }: { name: string }) {
  const shown = (Object.hasOwn(states, name) ? states[name] : undefined) ?? {
    turns: running,
  }
  const conversation: Conversation = {
    id: "switch",
    title: "Switch",
    phase: "idle",
    draft: [],
    ...shown,
  }
  return (
    <Provider store={makeStore()}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Transcript
          conversation={conversation}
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
          onTakeBack={() => {}}
        />
      </div>
      <ConversationNotification
        conversation={conversation}
        connection={{ phase: "ready", detail: "", retry: () => {} }}
        gatewayAvailable
      />
      {conversation.stagedModel && !conversation.modelAsked ? (
        <PendingModelSwitch
          from={{ agent: "claude", modelName: "Opus 5.5" }}
          to={{ agent: "codex", modelName: "GPT-6 Astra" }}
        />
      ) : null}
    </Provider>
  )
}
