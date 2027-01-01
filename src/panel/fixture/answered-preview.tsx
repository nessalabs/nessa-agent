import type { ComponentProps } from "react"
import { Provider } from "react-redux"
import { textContent, Transcript, type AnsweredAsk } from "../../conversation"
import { makeStore } from "../../store"
import { questionSamples } from "./question-samples"

type Conversation = ComponentProps<typeof Transcript>["conversation"]

const answers: Record<string, AnsweredAsk["choices"]> = {
  one: [{ key: "what", values: ["News about Claude"] }],
  three: [
    { key: "when", values: ["January 16 to 18"] },
    { key: "do", values: ["Watch the storms", "Eat well"] },
    { key: "stay", values: [], ownWords: "A cabin in the woods, if there is one" },
  ],
  many: [],
  long: [
    {
      key: "long",
      values: ["Option 5 wide wide wide wide "],
      ownWords:
        "None of the others.\nThis one only when nobody else needs it, and not before Monday.",
    },
  ],
}

function answered(name: keyof typeof questionSamples): Conversation {
  const [ask] = questionSamples[name]
  const { message = "", questions = [] } = ask ?? {}
  const base = { toolId: "", noticeId: "" }
  return {
    id: "answered",
    title: "Answered",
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
      tools: [],
    },
    turns: [
      {
        id: "run:user",
        from: "user",
        content: textContent("Can you help me with this?"),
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
          { ...base, offset: 0, kind: "text", text: "I need to know a little more." },
          {
            ...base,
            offset: 1,
            kind: "local_notice",
            noticeKind: "question",
            noticeId: "1",
            text: message,
            answered: { message, questions, choices: answers[name] ?? [] },
          },
          { ...base, offset: 2, kind: "text", text: "Thanks, that is all I need." },
        ],
      },
    ],
  } as unknown as Conversation
}

function decided(): Conversation {
  const base = answered("one")
  const question = "Retry failed payment events in place, or through a queue?"
  const sent = (id: string, said: string, more: object) => ({
    id,
    from: "user",
    turnId: id,
    receipt: "delivered",
    content: textContent(said),
    answered: {
      askId: id,
      question,
      options: ["Retry in place", "Add a retry queue"],
      picked: 1,
    },
    ...more,
  })
  return {
    ...base,
    turns: [
      base.turns[0],
      sent("delivered", "Add a retry queue", {}),
      sent("noted", "Add a retry queue. Only for refunds.", {}),
      sent("sending", "Add a retry queue", { receipt: "sending" }),
      sent("unsent", "Add a retry queue", {
        receipt: "sending",
        notSent: { words: "The gateway was away." },
      }),
    ],
  } as Conversation
}

export function AnsweredPreview({ name }: { name: string }) {
  return (
    <Provider store={makeStore()}>
      <div className="flex min-h-0 flex-1 flex-col">
        <Transcript
          conversation={
            name === "decision"
              ? decided()
              : answered(
                  Object.hasOwn(questionSamples, name)
                    ? (name as keyof typeof questionSamples)
                    : "one",
                )
          }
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
