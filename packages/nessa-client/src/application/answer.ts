import type { TurnFollowed, TurnOutcome } from "../generated/product.js"
import type { Following } from "./following.js"

export type Answer = {
  readonly turnId: string
  readonly outcome: TurnOutcome
  readonly text: string | undefined
}

export type AnswerState = "working" | "waiting_for_person"

export type AnswerOptions = {
  readonly signal?: AbortSignal
  readonly onState?: (state: AnswerState) => void
}

export async function answerOf(
  follow: (signal: AbortSignal | undefined) => Following<TurnFollowed>,
  { signal, onState }: AnswerOptions = {},
): Promise<Answer> {
  signal?.throwIfAborted()
  let state: AnswerState | undefined
  let answer: Answer | undefined
  for await (const { start, changes, more } of follow(signal)) {
    if (start) answer = undefined
    for (const change of changes) {
      if (change.state !== "ended") {
        if (change.state !== state) onState?.(change.state)
        state = change.state
      } else {
        answer = joined(answer, change)
      }
    }
    if (answer && !more) return answer
  }
  signal?.throwIfAborted()
  throw new Error("the follow of a turn ended before its answer")
}

function joined(
  before: Answer | undefined,
  { turnId, outcome, text }: TurnFollowed,
): Answer {
  if (turnId === undefined || outcome === undefined) {
    throw new Error("an ended turn has no outcome")
  }
  return {
    turnId,
    outcome,
    text: text === undefined ? before?.text : (before?.text ?? "") + text,
  }
}
