import { transcriptLinesKept } from "../../voice/model/phase"
import { maySendForPerson, suggested, type WaitingDecision } from "./waiting-decisions"

export type CallPhase = "idle" | "connecting" | "listening" | "speaking" | "dropped"

export interface CallLine {
  readonly who: "voice" | "you"
  readonly text: string
}

export interface CallState {
  readonly phase: CallPhase
  readonly startedAtMs?: number
  readonly lines: readonly CallLine[]
  readonly notice?: string
}

export const callIdle: CallState = { phase: "idle", lines: [] }

export const callLinesKept = transcriptLinesKept

export type CallEvent =
  | { readonly kind: "connecting" }
  | { readonly kind: "live"; readonly atMs: number }
  | { readonly kind: "speaking" }
  | { readonly kind: "listening" }
  | { readonly kind: "line"; readonly line: CallLine }
  | { readonly kind: "dropped"; readonly notice: string }
  | { readonly kind: "ended" }

export function callNext(state: CallState, event: CallEvent): CallState {
  switch (event.kind) {
    case "connecting":
      return { phase: "connecting", lines: [] }
    case "live":
      return state.phase === "connecting"
        ? { phase: "listening", startedAtMs: event.atMs, lines: state.lines }
        : state
    case "speaking":
    case "listening":
      return state.phase === "listening" || state.phase === "speaking"
        ? { ...state, phase: event.kind }
        : state
    case "line":
      return callLive(state)
        ? { ...state, lines: [...state.lines, event.line].slice(-callLinesKept) }
        : state
    case "dropped":
      return state.phase === "idle"
        ? state
        : { phase: "dropped", lines: state.lines, notice: event.notice }
    case "ended":
      return callIdle
  }
}

export function callLive(state: Pick<CallState, "phase">): boolean {
  return state.phase === "listening" || state.phase === "speaking"
}

export function callOn(state: Pick<CallState, "phase">): boolean {
  return state.phase !== "idle" && state.phase !== "dropped"
}

export type CallAct =
  | { readonly kind: "open"; readonly askId: string }
  | {
      readonly kind: "fill"
      readonly askId: string
      readonly choice: number
      readonly note?: string
    }
  | { readonly kind: "fill-own"; readonly askId: string; readonly text: string }
  | { readonly kind: "send"; readonly askId: string; readonly grantId?: string }
  | { readonly kind: "undo"; readonly askId: string }
  | { readonly kind: "later"; readonly askId: string }
  | { readonly kind: "rethink"; readonly askId: string; readonly reason: string }

export type CallActAnswer =
  | "opened"
  | "filled"
  | "held"
  | "undone"
  | "already-sent"
  | "moved"
  | "easy-only"
  | "nothing-filled"
  | "nothing-held"
  | "no-such-choice"
  | "not-by-voice"
  | "gone"
  | "locked"

export type CallNotice =
  | { readonly kind: "showing"; readonly askId: string; readonly question: string }
  | {
      readonly kind: "queue"
      readonly asks: readonly { readonly askId: string; readonly question: string }[]
    }
  | {
      readonly kind: "added"
      readonly askId: string
      readonly question: string
      readonly brief?: string
    }
  | {
      readonly kind: "answered-elsewhere"
      readonly askId: string
      readonly question: string
    }
  | { readonly kind: "held"; readonly askId: string; readonly words: string }
  | { readonly kind: "sent"; readonly askId: string }
  | { readonly kind: "not-sent"; readonly askId: string }
  | { readonly kind: "undone"; readonly askId: string }

export function voiceDecisionBrief(
  decision: Pick<WaitingDecision, "title" | "ask">,
): string {
  const { ask } = decision
  const lines: string[] = [`${ask.question} (in ${decision.title})`]
  if (ask.summary) lines.push(`Summary: ${ask.summary}`)
  if (ask.background) lines.push(`Background: ${ask.background}`)
  lines.push("Choices:")
  ask.choices.forEach((choice, index) => {
    const number = index + 1
    const tags: string[] = []
    if (index === ask.recommended) tags.push("recommended")
    if (choice.undo) tags.push(`undo: ${choice.undo}`)
    if (choice.picks) tags.push(`the person picks the ${choice.picks} on screen`)
    const suffix = tags.length > 0 ? ` [${tags.join(", ")}]` : ""
    lines.push(
      `  ${number}. ${choice.label}${suffix}${choice.consequence ? ` — ${choice.consequence}` : ""}`,
    )
  })
  if (ask.reason) lines.push(`Reason for recommendation: ${ask.reason}`)
  if (ask.assumptions && ask.assumptions.length > 0) {
    lines.push("Assumptions:")
    for (const assumption of ask.assumptions) {
      lines.push(`  - [${assumption.basis}] ${assumption.text}`)
    }
  }
  return lines.join("\n")
}

export function byVoice(decision: Pick<WaitingDecision, "page" | "ask">): boolean {
  return decision.page === undefined && decision.ask.access === undefined
}

export function voiceMaySend(
  decision: Pick<WaitingDecision, "page" | "ask">,
  choice: number,
): boolean {
  return byVoice(decision) && maySendForPerson(decision.ask.choices[choice])
}

export function voiceFillable(
  decision: Pick<WaitingDecision, "page" | "ask">,
  choice: number,
): CallActAnswer | undefined {
  if (!byVoice(decision)) return "not-by-voice"
  if (decision.ask.choices[choice] === undefined) return "no-such-choice"
  return undefined
}

export function voiceIntro(decision: Pick<WaitingDecision, "ask">): string {
  const pick = suggested(decision.ask)
  return pick
    ? `${decision.ask.question} The agent suggests ${pick.label}.`
    : decision.ask.question
}

export function callClock(sinceMs: number | undefined, nowMs: number): string {
  if (sinceMs === undefined) return "0:00"
  const seconds = Math.max(0, Math.floor((nowMs - sinceMs) / 1000))
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`
}
