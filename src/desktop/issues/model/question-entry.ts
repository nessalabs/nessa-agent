import type { Decision, WaitingDecision } from "../../workspace"

export type QuestionRecord =
  | { readonly state: "none" }
  | {
      readonly state: "reading" | "read" | "failed"
      readonly decisions?: readonly Decision[]
    }

export type QuestionView =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | { readonly kind: "open"; readonly waiting: WaitingDecision }
  | {
      readonly kind: "decided"
      readonly answer: string
      readonly auto: boolean
      readonly atMs: number | undefined
    }
  | { readonly kind: "replaced" }
  | { readonly kind: "elsewhere" }
  | { readonly kind: "forgotten" }

export function questionView({
  askId,
  waiting,
  held,
  sent,
  record,
}: {
  readonly askId: string
  readonly waiting: WaitingDecision | undefined
  readonly held: boolean
  readonly sent: string | undefined
  readonly record: QuestionRecord
}): QuestionView {
  if (held) return { kind: "decided", answer: sent ?? "", auto: false, atMs: undefined }
  if (waiting) return { kind: "open", waiting }
  const decisions = record.state === "none" ? undefined : record.decisions
  const found = decisions?.find((each) => each.ask.askId === askId)
  if (found) {
    const outcome = found.outcome
    if (outcome.state === "waiting") return { kind: "elsewhere" }
    if (outcome.state === "replaced") return { kind: "replaced" }
    const choice =
      outcome.choice === undefined ? undefined : found.ask.choices[outcome.choice]
    return {
      kind: "decided",
      answer: choice?.label ?? outcome.text,
      auto: outcome.auto === true,
      atMs: outcome.atMs,
    }
  }
  if (record.state === "read") return { kind: "forgotten" }
  if (record.state === "reading") return { kind: "reading" }
  return { kind: "unread" }
}
