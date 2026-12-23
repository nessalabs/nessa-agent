import type { ArtifactChanged, NessaClient } from "@nessa/client"
import { Refusal } from "@nessa/client"
import type { ArtifactChanges } from "../../application/ports"
import {
  artifactIdentity,
  artifactIn,
  type ArtifactChange,
  type ArtifactKey,
} from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"

type Listener = (change: ArtifactChange) => void

export interface ArtifactFollowClient {
  readonly artifacts: Pick<NessaClient["artifacts"], "follow">
}

export interface ArtifactFollowPorts {
  readonly clientOf: (gatewayId: string) => Promise<ArtifactFollowClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
}

export interface ArtifactChangeHub extends ArtifactChanges {
  take(gatewayId: string, change: ArtifactChanged): void
}

export const longestFollowWaitMs = 60_000

export function artifactChangeOf(
  gatewayId: string,
  { conversationId, artifactId, kind, change }: ArtifactChanged,
): ArtifactChange {
  const key = artifactIn(qualifyEntityId(gatewayId, conversationId), artifactId)
  return kind === "unpublished"
    ? { kind: "removed", key }
    : { kind: "changed", key, change }
}

const gone = "artifact_not_found"
const full = "follow_limit_reached"

export function artifactChangeHub(ports: ArtifactFollowPorts): ArtifactChangeHub {
  const listeners = new Map<string, Set<Listener>>()
  const follows = new Map<string, { users: number; stop: () => void }>()
  const tell = (change: ArtifactChange) => {
    for (const listener of [...(listeners.get(artifactIdentity(change.key)) ?? [])])
      listener(change)
  }

  const open = (key: ArtifactKey) => {
    const { gatewayId, artifactId } = key
    const given = new AbortController()
    const { signal } = given
    let wait = ports.retryMs
    let stopWaiting: (() => void) | undefined
    let refused: ArtifactFollowClient | undefined
    const later = () => {
      if (signal.aborted) return
      stopWaiting = ports.after(wait, () => void begin())
      wait = Math.min(wait * 2, longestFollowWaitMs)
    }
    const begin = async () => {
      let client: ArtifactFollowClient | undefined
      try {
        client = await ports.clientOf(gatewayId)
        if (signal.aborted || client === refused) return later()
        for await (const { changes } of client.artifacts.follow(artifactId, { signal })) {
          wait = ports.retryMs
          for (const { change } of changes) tell({ kind: "changed", key, change })
        }
      } catch (cause) {
        if (cause instanceof Refusal && cause.code === gone) {
          if (!signal.aborted) tell({ kind: "removed", key })
          return
        }
        if (cause instanceof Refusal && cause.code !== full) refused = client
        later()
      }
    }
    void begin()
    return () => {
      given.abort()
      stopWaiting?.()
    }
  }

  const join = (key: ArtifactKey) => {
    const id = artifactIdentity(key)
    const held = follows.get(id) ?? { users: 0, stop: open(key) }
    held.users += 1
    follows.set(id, held)
    return () => {
      held.users -= 1
      if (held.users > 0) return
      held.stop()
      follows.delete(id)
    }
  }

  return {
    take(gatewayId, wire) {
      tell(artifactChangeOf(gatewayId, wire))
    },
    follow(key, listener) {
      const id = artifactIdentity(key)
      const held = listeners.get(id) ?? new Set()
      held.add(listener)
      listeners.set(id, held)
      const leave = join(key)
      let following = true
      return () => {
        if (!following) return
        following = false
        leave()
        held.delete(listener)
        if (held.size === 0 && listeners.get(id) === held) listeners.delete(id)
      }
    },
  }
}
