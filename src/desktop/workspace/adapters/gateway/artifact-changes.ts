import type { ArtifactChanged } from "@nessa/client"
import type { ArtifactChanges } from "../../application/ports"
import type { ArtifactChange } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"

export interface ArtifactChangeHub extends ArtifactChanges {
  take(gatewayId: string, change: ArtifactChanged): void
}

export function artifactChangeOf(
  gatewayId: string,
  change: ArtifactChanged,
): ArtifactChange | undefined {
  const key = {
    sessionId: qualifyEntityId(gatewayId, change.conversationId),
    artifactId: change.artifactId,
  }
  if (change.kind === "unpublished")
    return { kind: "removed", key, change: change.change }
  if (change.kind === "comments") return { kind: "comments", key, change: change.change }
  if (change.version === undefined) return undefined
  return { kind: "version", key, version: change.version, change: change.change }
}

export function artifactChangeHub(): ArtifactChangeHub {
  const listeners = new Map<string, Set<(change: ArtifactChange) => void>>()
  return {
    take(gatewayId, wire) {
      const change = artifactChangeOf(gatewayId, wire)
      if (!change) return
      for (const listener of [...(listeners.get(change.key.sessionId) ?? [])])
        listener(change)
    },
    follow(sessionId, listener) {
      const held = listeners.get(sessionId) ?? new Set()
      held.add(listener)
      listeners.set(sessionId, held)
      return () => {
        held.delete(listener)
        if (held.size === 0 && listeners.get(sessionId) === held)
          listeners.delete(sessionId)
      }
    },
  }
}
