import type { ArtifactVersion } from "./artifacts"
import { isStillLooking } from "./investigation/wording"
import { agentName, agentOf, type SessionSummary } from "./workspace-index"

export function outlineWriter(
  session:
    Pick<SessionSummary, "running" | "runningSinceOnGateway" | "model"> | undefined,
  newest: Pick<ArtifactVersion, "author" | "recordedAt"> | undefined,
): string | undefined {
  if (newest?.author.kind !== "agent") return undefined
  if (!isStillLooking(session, newest.recordedAt)) return undefined
  return session && agentName(agentOf(session.model))
}
