import { matrix, type Feature } from "@nessalabs/lightbox"
import { useState } from "react"
import { useClock } from "../../clock"
import type { AgentView } from "../model/agent-view"
import type { ViewClock } from "../model/view-timer"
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
          onTimer={async () => {}}
        />
      </div>
    )
  },
  { widths: [320] },
)

const minute = 60_000

const clocks = {
  running: { state: "running", endsAtMs: 19 * minute + 42_000 },
  "last hour": { state: "running", lengthMs: 90 * minute, endsAtMs: 62 * minute + 5_000 },
  paused: { state: "paused", leftMs: 12 * minute + 4_000 },
  "just rang": { state: "finished", endsAtMs: 0, openUntilMs: 60 * minute },
  "put away": { state: "finished", endsAtMs: 0 },
  "just cancelled": {
    state: "cancelled",
    leftMs: 12 * minute + 4_000,
    openUntilMs: 10 * minute,
  },
  cancelled: { state: "cancelled", leftMs: 12 * minute + 4_000 },
  "not kept": undefined,
} as const satisfies Record<string, Partial<ViewClock> | undefined>

const labels = {
  short: "Pasta",
  usual: "20 minute timer",
  long: "Take the sourdough out of the oven and turn it",
} as const

export const Timer = matrix(
  {
    clock: Object.keys(clocks) as (keyof typeof clocks)[],
    label: Object.keys(labels) as (keyof typeof labels)[],
    disabled: [false, true],
  },
  ({ clock, label, disabled }) => {
    const shown: Partial<ViewClock> | undefined = clocks[clock]
    const from = useClock()
    const [opened] = useState(from)
    const later = (at: number | undefined) => (at === undefined ? at : opened + at)
    return (
      <div style={{ padding: 16 }}>
        <AgentViewCard
          view={{
            viewId: "0123456789abcdef0123456789abcdef",
            version: "1.0",
            state: "open",
            kind: "timer",
            timer: { label: labels[label], seconds: 1200 },
            clock: shown && {
              state: "running",
              revision: 1,
              lengthMs: 20 * minute,
              ...shown,
              endsAtMs: later(shown.endsAtMs),
              openUntilMs: later(shown.openUntilMs),
            },
            fallback: "A 20 minute timer is running.",
          }}
          disabled={disabled}
          onPress={() => {}}
          onTimer={async () => {}}
        />
      </div>
    )
  },
  { widths: [320] },
)
