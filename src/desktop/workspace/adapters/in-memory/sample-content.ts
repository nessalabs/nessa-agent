import type { Companion } from "../../model/companion"
import type { ModelRef, SessionStatus } from "../../model/workspace-index"
import type {
  Approval,
  ApprovalOption,
  FilePart,
  Part,
  TranscriptLease,
  TranscriptRuntime,
  TurnMessage,
} from "../../model/transcript"

export const sampleApprovalOptions: readonly ApprovalOption[] = [
  { id: "deny", label: "Deny", choice: "deny" },
  { id: "always", label: "Always allow this command", choice: "always" },
  { id: "once", label: "Allow once", choice: "once" },
]

export const models = {
  opus: { provider: "anthropic", modelId: "claude-opus-5" },
  sonnet: { provider: "anthropic", modelId: "claude-sonnet-5" },
  fable: { provider: "anthropic", modelId: "claude-fable-5-1" },
  astra: { provider: "openai", modelId: "gpt-6-astra" },
  sol: { provider: "openai", modelId: "gpt-5.6-sol" },
  minimax: { provider: "opencode", modelId: "opencode/minimax-m3" },
  pickle: { provider: "opencode", modelId: "opencode/big-pickle" },
} satisfies Record<string, ModelRef>

export const text = (value: string): Part => ({ kind: "text", text: value })
export const read = (detail: string): Part => ({
  kind: "step",
  step: "read",
  label: "Read",
  detail,
})
export const ran = (detail: string): Part => ({
  kind: "step",
  step: "run",
  label: "Ran",
  detail,
})
export const searched = (detail: string): Part => ({
  kind: "step",
  step: "search",
  label: "Searched for",
  detail,
})
export const edited = (detail: string, added: number, removed?: number): Part => ({
  kind: "step",
  step: "edit",
  label: "Edited",
  detail,
  added,
  removed,
})

export interface SampleSession {
  readonly id: string
  readonly channelId: string
  readonly title: string
  readonly model: ModelRef
  readonly status?: SessionStatus
  readonly updated: number
  readonly started?: number
  readonly preview: string
  readonly now?: string
  readonly pinned?: boolean
  readonly unread?: boolean
  readonly activity?: readonly [label: string, seconds: number]
  readonly approval?: Omit<Approval, "answering" | "failure">
  readonly runtime?: TranscriptRuntime
  readonly lease?: TranscriptLease
  readonly companions?: readonly Companion[]
  readonly published?: readonly FilePart[]
  readonly messages: readonly (readonly [
    "user" | "agent" | "note",
    number,
    readonly Part[],
    Pick<TurnMessage, "artifact" | "threadAsk" | "views" | "retriedAs">?,
  ])[]
}

export function exchange(
  prompt: string,
  reply: string,
  at: number,
  steps: readonly Part[] = [],
): SampleSession["messages"] {
  return [
    ["user", at + 6, [text(prompt)]],
    ["agent", at, [...steps, text(reply)]],
  ]
}

export const asTurns = (
  sessionId: string,
  messages: SampleSession["messages"],
): SampleSession["messages"] =>
  messages.map(([role, at, parts, asked], index) =>
    role === "agent"
      ? [role, at, parts, { ...asked, retriedAs: [`${sessionId}-${index}`] }]
      : [role, at, parts, asked],
  )
