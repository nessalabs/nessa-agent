import type { Feature } from "@nessalabs/lightbox"
import type { CardRow } from "../model/card-rows"
import { ChatCard, type ChatCardState } from "./chat-card"

export default {
  title: "Workspace/Chat card",
  about: "What a chat says of itself when a person points at it.",
  widths: [420, 900],
} satisfies Feature

const nothing = () => undefined
const working: ChatCardState = { words: "Working", needsYou: false }
const needsYou: ChatCardState = { words: "Needs you", needsYou: true }

const code = (branch: string | null, additions = 212, deletions = 38): CardRow => ({
  kind: "code",
  repository: "nessa-agent",
  branch,
  lines: additions + deletions > 0 ? { additions, deletions } : null,
})

type Pull = Extract<CardRow, { kind: "pull" }>
const pull = (state: Pull["state"], words: string, mark: Pull["mark"]): CardRow => ({
  kind: "pull",
  number: 214,
  url: "https://github.com/nessalabs/nessa-agent/pull/214",
  state,
  words,
  mark,
})

const card = (
  rows: readonly CardRow[],
  {
    title = "Reconnect storm after sleep",
    state = working,
    question,
  }: { title?: string; state?: ChatCardState | null; question?: string } = {},
) => ({
  render: () => (
    <div style={{ height: 180 }}>
      <ChatCard
        title={title}
        state={state}
        question={question}
        rows={rows}
        place={{ x: 16, y: 16, origin: "0 0" }}
        onAct={nothing}
      />
    </div>
  ),
})

const branch = "claude/reconnect-storm"

export const NothingReadYet = card([])
export const ChecksRunning = card([
  code(branch),
  pull("open", "Checks running", { kind: "counted", done: 9, total: 14 }),
])
export const ChecksRunningUncounted = card([
  code(branch),
  pull("open", "Checks running", { kind: "running" }),
])
export const CheckFailed = card([
  code(branch),
  pull("open", "Safari tests failed", { kind: "failed" }),
])
export const ReadyToMerge = card([
  code(branch),
  pull("open", "Ready to merge", { kind: "passed" }),
])
export const Draft = card([code(branch), pull("draft", "Draft", { kind: "passed" })])
export const Merged = card([code(branch, 0, 0), pull("merged", "Merged", null)])
export const Closed = card([code(branch), pull("closed", "Closed", null)])
export const ConnectGithub = card([code(branch), { kind: "connect", gateway: "local" }])
export const NoBranch = card([code(null)])
export const SimpleMode = card([
  {
    kind: "changed",
    words: "6 files changed",
    lines: { additions: 212, deletions: 38 },
  },
  pull("open", "Ready to merge", { kind: "passed" }),
])
export const FilesMade = card(
  [
    { kind: "file", file: "one", name: "Trip planner.html" },
    { kind: "file", file: "two", name: "Lisbon notes.md" },
  ],
  { title: "Plan the Lisbon trip", state: { words: "3h", needsYou: false } },
)
export const NeedsYouWithLongWords = card(
  [
    code("claude/rate-limit-for-every-gateway-and-its-clients", 12_340, 9_876),
    pull("open", "Conversation stress on the slowest machine in the house failed", {
      kind: "failed",
    }),
  ],
  {
    title: "Rate limit headers for every gateway, its clients and their clients",
    state: needsYou,
    question:
      "Where should the rate limit be counted: at the gateway, or in each client that asks it, and what should a client that never heard of it do when the answer is late?",
  },
)
