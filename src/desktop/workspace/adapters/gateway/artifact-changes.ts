import type { ClientFollows } from "@nessa/client/internal"
import { Refusal } from "@nessa/client/internal"
import type { ArtifactChanges } from "../../application/ports"
import {
  artifactIdentity,
  type ArtifactChange,
  type ArtifactKey,
} from "../../model/artifacts"
import { withOrWithoutChat } from "./without-chat"

type Listener = (change: ArtifactChange) => void

export interface ArtifactFollowClient {
  readonly artifacts: Pick<ClientFollows["artifacts"], "follow">
}

export interface ArtifactFollowPorts {
  readonly clientOf: (gatewayId: string) => Promise<ArtifactFollowClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
}

export const longestFollowWaitMs = 60_000

const isGone = (error: unknown) =>
  error instanceof Refusal && error.code === "artifact_not_found"

export function artifactChangeHub(ports: ArtifactFollowPorts): ArtifactChanges {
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
    const later = () => {
      if (signal.aborted) return
      stopWaiting = ports.after(wait, () => void begin())
      wait = Math.min(wait * 2, longestFollowWaitMs)
    }
    const begin = async () => {
      try {
        const client = await ports.clientOf(gatewayId)
        if (signal.aborted) return
        const through = async (options: { sessionId?: string }) => {
          const steps = client.artifacts.follow(artifactId, { ...options, signal })
          for await (const { changes } of steps) {
            wait = ports.retryMs
            for (const { revision: change } of changes)
              tell({ kind: "changed", key, change })
          }
        }
        await withOrWithoutChat(
          key,
          (conversationId) => through({ sessionId: conversationId }),
          () => through({}),
          isGone,
        )
      } catch (cause) {
        if (isGone(cause)) {
          if (!signal.aborted) tell({ kind: "removed", key })
          return
        }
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
