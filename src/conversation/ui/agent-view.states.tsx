import { matrix, type Feature } from "@nessalabs/lightbox"
import type { AgentView } from "../model/agent-view"
import { AgentViewCard } from "./agent-view"

export default {
  title: "Conversation/Agent view",
  about: "A small card an agent shows in the chat, and what it becomes once answered.",
} satisfies Feature

const drafts = {
  "Short message": {
    to: "Priya",
    text: "Running about 10 minutes late, sorry! Start without me and I’ll catch up.",
  },
  Email: {
    to: "facilities@northwind.example",
    subject: "Broken lift on the third floor",
    text: "Hello,\n\nThe lift has been stuck since Monday. Could somebody look at it this week?\n\nThanks,\nSam",
  },
  "Long buttons": {
    to: "Priya",
    text: "Running about 10 minutes late, sorry!",
  },
  "Long words": {
    to: "#announcements-for-the-whole-northern-region-and-its-partners in Slack",
    text: `${"https://northwind.example/a/very/long/address/without/a/break".repeat(3)}\n${"Every line counts. ".repeat(60)}`,
  },
} as const

const actions = [
  { id: "send", label: "Send", answer: "Send it." },
  { id: "shorter", label: "Shorter", answer: "Make it shorter." },
  { id: "drop", label: "Don’t send", answer: "Don’t send it." },
]

const longActions = [
  { id: "send", label: "Send it to everyone now", answer: "Send it." },
  { id: "shorter", label: "Make it a little shorter", answer: "Make it shorter." },
  { id: "drop", label: "Don’t send it just yet", answer: "Don’t send it." },
]

const states = {
  open: { state: "open" },
  pressing: { state: "open", pressing: "send" },
  "gateway away": { state: "open", disabled: true },
  answered: { state: "answered", pressed: "send" },
  ended: { state: "ended" },
} as const

export const MessageDraft = matrix(
  {
    draft: Object.keys(drafts) as (keyof typeof drafts)[],
    state: Object.keys(states) as (keyof typeof states)[],
  },
  ({ draft, state }) => {
    const shown: {
      state: AgentView["state"]
      pressed?: string
      pressing?: string
      disabled?: boolean
    } = states[state]
    return (
      <div style={{ padding: 16 }}>
        <AgentViewCard
          view={{
            viewId: "0123456789abcdef0123456789abcdef",
            version: "1.0",
            state: shown.state,
            pressed: shown.pressed,
            kind: "message",
            message: drafts[draft],
            actions: draft === "Long buttons" ? longActions : actions,
            fallback: "A message is ready.",
          }}
          pressing={shown.pressing}
          disabled={shown.disabled}
          onPress={() => {}}
        />
      </div>
    )
  },
  { widths: [320] },
)
