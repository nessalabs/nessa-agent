import type { Sending } from "../model/send"
import type { ScorecardSource } from "./ports"

const kept = new WeakMap<ScorecardSource, Map<string, Sending["unanswered"]>>()
const none: Sending["unanswered"] = new Map()

export const unansweredOf = (source: ScorecardSource, sessionId: string) =>
  kept.get(source)?.get(sessionId) ?? none

export function keepUnanswered(
  source: ScorecardSource,
  sessionId: string,
  unanswered: Sending["unanswered"],
): void {
  const chats = kept.get(source) ?? new Map<string, Sending["unanswered"]>()
  if (unanswered.size > 0) chats.set(sessionId, unanswered)
  else chats.delete(sessionId)
  kept.set(source, chats)
}
