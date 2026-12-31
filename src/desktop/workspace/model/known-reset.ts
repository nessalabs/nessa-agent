import { parseQualifiedId } from "./gateway-id"
import type { Transcript } from "./transcript"
import { agentOf, type SessionSummary } from "./workspace-index"

export function knownReset(
  {
    sessions,
    transcripts,
  }: {
    readonly sessions: Readonly<Record<string, SessionSummary>>
    readonly transcripts: Readonly<Record<string, Transcript>>
  },
  sessionId: string,
  now: number,
): number | null {
  const place = (id: string) => {
    const session = Object.hasOwn(sessions, id) ? sessions[id] : undefined
    return session && `${agentOf(session.model)} ${parseQualifiedId(id).gatewayId}`
  }
  const own = place(sessionId)
  if (own === undefined) return null
  let latest: number | null = null
  for (const [id, { messages }] of Object.entries(transcripts)) {
    if (place(id) !== own) continue
    for (const message of messages) {
      const usageLimit = "usageLimit" in message ? message.usageLimit : undefined
      if (usageLimit?.recovery !== "timed_reset") continue
      const at = usageLimit.resetsAtClientMs
      if (at !== undefined && at > now && (latest === null || at > latest)) latest = at
    }
  }
  return latest
}
