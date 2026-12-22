import type { ArtifactChanged } from "@nessa/client"
import type { ArtifactChanges } from "../../application/ports"
import { artifactIdentity, artifactIn, type ArtifactChange } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"

export interface ArtifactChangeHub extends ArtifactChanges {
  take(gatewayId: string, change: ArtifactChanged): void
}

export function artifactChangeOf(
  gatewayId: string,
  change: ArtifactChanged,
): ArtifactChange | undefined {
  const key = artifactIn(
    qualifyEntityId(gatewayId, change.conversationId),
    change.artifactId,
  )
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
      for (const listener of [...(listeners.get(artifactIdentity(change.key)) ?? [])])
        listener(change)
    },
    follow(key, listener) {
      const id = artifactIdentity(key)
      const held = listeners.get(id) ?? new Set()
      held.add(listener)
      listeners.set(id, held)
      return () => {
        held.delete(listener)
        if (held.size === 0 && listeners.get(id) === held) listeners.delete(id)
      }
    },
  }
}
