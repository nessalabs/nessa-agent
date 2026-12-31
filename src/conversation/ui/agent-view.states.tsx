import { matrix, type Feature } from "@nessalabs/lightbox"
import { useEffect, useState } from "react"
import { useClock } from "../../clock"
import { createLivePage } from "../application/live-page"
import { createMessageEdits } from "../application/message-edits"
import { createPullChecks } from "../application/pull-checks"
import type { AgentView } from "../model/agent-view"
import type { CheckRun, PullFacts, PullRead } from "../model/pull-checks"
import type { ViewClock } from "../model/view-timer"
import { AgentViewCard } from "./agent-view"
import { MessageEditsProvider } from "./message-edits"
import { PullChecksProvider } from "./pull-checks-card"
import { AgentPagesProvider, type PageFrame } from "./use-live-page"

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
  edited: { state: "open", typing: "Ten minutes late.\nStart without me!" },
  emptied: { state: "open", typing: "" },
  "too long": { state: "open", typing: "Every line counts. ".repeat(220) },
  "changed while typing": {
    state: "open",
    typing: "Ten minutes late, sorry!",
    over: "Running late!",
  },
  answered: { state: "answered", pressed: "send" },
  "answered with a change": {
    state: "answered",
    pressed: "send",
    words: "Ten minutes late. Start without me!",
  },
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
      words?: string
      typing?: string
      over?: string
    } = states[state]
    const view: AgentView = {
      viewId: "0123456789abcdef0123456789abcdef",
      version: "1.0",
      state: shown.state,
      pressed: shown.pressed,
      words: shown.words,
      kind: "message",
      message: drafts[draft],
      actions: draft === "Long buttons" ? longActions : actions,
      fallback: "A message is ready.",
    }
    const [edits] = useState(() => {
      const made = createMessageEdits()
      const { typing, over = drafts[draft].text } = shown
      const message = { ...drafts[draft], text: over }
      if (typing !== undefined) made.type({ ...view, message }, typing)
      return made
    })
    return (
      <MessageEditsProvider value={edits}>
        <div style={{ padding: 16 }}>
          <AgentViewCard
            view={view}
            pressing={shown.pressing}
            disabled={shown.disabled}
            onPress={() => {}}
            onTimer={async () => {}}
          />
        </div>
      </MessageEditsProvider>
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

const pageHeights = ["short", "medium", "tall"] as const
const pageStates = [
  "shown",
  "long buttons",
  "opening",
  "closed",
  "stopped",
  "full",
  "refused",
  "took-keys",
  "answered",
  "ended",
] as const
const pageAnswers = {
  full: "full",
  refused: "refused",
} as const
const pageTitles = {
  short: "Tempo",
  long: "Everything we still have to buy for the trip to the northern lakes",
} as const

const pageDigest = "sha256:page"
const pageName = `0123456789abcdef0123456789abcdef:${pageDigest}`

const StillPage: PageFrame = ({ html }) => <div style={{ padding: 16 }}>{html}</div>
const TakesKeys: PageFrame = ({ onLeft }) => {
  useEffect(() => onLeft("took-keys"), [onLeft])
  return null
}

export const Page = matrix(
  {
    state: pageStates,
    height: pageHeights,
    title: Object.keys(pageTitles) as (keyof typeof pageTitles)[],
  },
  ({ state, height, title }) => {
    const [pages] = useState(() => {
      const live = createLivePage(
        {
          draw: () =>
            state === "opening"
              ? new Promise(() => {})
              : Promise.resolve(
                  Object.hasOwn(pageAnswers, state)
                    ? pageAnswers[state as keyof typeof pageAnswers]
                    : "drawn",
                ),
          gone: () => {},
          tryAgain: () => {},
        },
        state === "stopped" ? [pageName] : [],
      )
      if (state === "closed") {
        live.offer(pageName)
        live.close(pageName)
      }
      return {
        live,
        read: () => Promise.resolve(new Blob(["The agent’s page"])),
        Frame: state === "took-keys" ? TakesKeys : StillPage,
      }
    })
    return (
      <AgentPagesProvider value={pages}>
        <div style={{ padding: 16 }}>
          <AgentViewCard
            view={{
              viewId: "0123456789abcdef0123456789abcdef",
              version: "1.0",
              state: state === "ended" || state === "answered" ? state : "open",
              ...(state === "answered" ? { pressed: "done" } : {}),
              kind: "page",
              page: {
                artifactId: "a1",
                title: pageTitles[title],
                height,
                file: { name: "page.html", version: 1, digest: pageDigest, size: 20 },
              },
              actions:
                state === "long buttons"
                  ? longActions
                  : [
                      { id: "done", label: "Done", answer: "I am done." },
                      { id: "change", label: "Change it", answer: "Change it." },
                    ],
              fallback: "A page is ready.",
            }}
            sessionId="chat"
            onPress={() => {}}
            onTimer={async () => {}}
          />
        </div>
      </AgentPagesProvider>
    )
  },
  { widths: [320] },
)

const checkRuns = (pass: number, fail: number, pending: number): CheckRun[] =>
  [
    ...Array.from({ length: pass }, () => ["Lint", "pass", "Successful"] as const),
    ...Array.from({ length: fail }, () => ["Unit tests", "fail", "Failed"] as const),
    ...Array.from(
      { length: pending },
      () => ["Browser tests", "pending", "Running"] as const,
    ),
  ].map(([name, status, detail]) => ({ name, status, detail }))

const pullRead = (given: Partial<PullFacts>): PullRead => ({
  kind: "read",
  pull: {
    title: "Put the composer on one line",
    state: "open",
    checks: "pending",
    runs: [],
    everyCheckTold: true,
    ...given,
  },
})

const pullReads: Readonly<Record<string, PullRead | undefined>> = {
  "not read": undefined,
  running: pullRead({ runs: checkRuns(9, 0, 5) }),
  "running, one failed": pullRead({ checks: "fail", runs: checkRuns(9, 1, 4) }),
  "running, too many": pullRead({ runs: checkRuns(60, 0, 4), everyCheckTold: false }),
  passed: pullRead({ checks: "pass", runs: checkRuns(14, 0, 0) }),
  failed: pullRead({ checks: "fail", runs: checkRuns(12, 2, 0) }),
  "long title": pullRead({
    title: "Keep the composer’s model name, its microphone and the drafts on one line",
    runs: checkRuns(9, 0, 5),
  }),
  "no checks": pullRead({}),
  merged: pullRead({ state: "merged", checks: "pass" }),
  closed: pullRead({ state: "closed", checks: "pass" }),
  "signed out": { kind: "trouble", why: "signedOut" },
  "not theirs": { kind: "notTheirs" },
  ended: undefined,
}

export const PullChecks = matrix(
  { state: Object.keys(pullReads) },
  ({ state }) => {
    const [reads] = useState(() => ({
      checks: createPullChecks({
        elapsed: () => 0,
        after: (ms, run) => {
          if (ms === 0) queueMicrotask(run)
          return () => {}
        },
      }),
      placeOf: () => ({
        gateway: "here",
        read: () => {
          const said = pullReads[state]
          return said ? Promise.resolve(said) : new Promise<PullRead>(() => {})
        },
      }),
    }))
    return (
      <PullChecksProvider value={reads}>
        <div style={{ padding: 16 }}>
          <AgentViewCard
            view={{
              viewId: "0123456789abcdef0123456789abcdef",
              version: "1.0",
              state: state === "ended" ? "ended" : "open",
              kind: "checks",
              checks: { repository: "nessalabs/nessa-agent", number: 12 },
              fallback: "The checks passed.",
            }}
            sessionId="chat"
            onPress={() => {}}
            onTimer={async () => {}}
          />
        </div>
      </PullChecksProvider>
    )
  },
  { widths: [320] },
)
