import type { ArtifactChanged, NessaClient } from "@nessa/client"
import { NessaRpcError } from "@nessa/client"
import type { ArtifactChanges } from "../../application/ports"
import {
  artifactIdentity,
  artifactIn,
  type ArtifactChange,
  type ArtifactKey,
} from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"

type Listener = (change: ArtifactChange) => void

export interface FollowClient {
  readonly subscriptions: Pick<NessaClient["subscriptions"], "artifact">
}

export interface ArtifactFollowPorts {
  readonly clientOf: (gatewayId: string) => Promise<FollowClient>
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
  const key =
    conversationId === undefined
      ? { gatewayId, artifactId }
      : artifactIn(qualifyEntityId(gatewayId, conversationId), artifactId)
  return kind === "unpublished"
    ? { kind: "removed", key }
    : { kind: "changed", key, change }
}

const isGone = (code: string | undefined) => code === "artifact_not_found"
const notFollowable: ReadonlySet<string | undefined> = new Set([
  "forbidden",
  "invalid_request",
])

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
    const ended = (code: string | undefined) => {
      if (signal.aborted) return
      if (isGone(code)) return tell({ kind: "removed", key })
      if (notFollowable.has(code)) return
      stopWaiting = ports.after(wait, () => void begin())
      wait = Math.min(wait * 2, longestFollowWaitMs)
    }
    const begin = async () => {
      try {
        const client = await ports.clientOf(gatewayId)
        if (signal.aborted) return
        const { change } = await client.subscriptions.artifact(
          artifactId,
          { ended: (end) => ended(end.code) },
          { signal },
        )
        if (signal.aborted) return
        wait = ports.retryMs
        tell({ kind: "changed", key, change })
      } catch (cause) {
        ended(cause instanceof NessaRpcError ? cause.code : undefined)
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
