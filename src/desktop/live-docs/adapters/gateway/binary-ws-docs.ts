import {
  fromBase64,
  type ConnectionState,
  type DocsListener,
} from "@nessa/client/internal"
import {
  createBinaryWsDocClient,
  type BinarySocket,
  type BinaryWsDocClient,
} from "./binary-ws-client"
import type { SyncFrame } from "./binary-sync-codec"
import type { DocsConnection } from "./doc-link"
import type { DocClient, GatewayDocs, JoinedDoc } from "./gateway-docs"

export interface BinaryWsEndpoint {
  readonly url: string
  readonly ticket?: string
}

export interface BinaryWsDocsOptions {
  readonly control: Pick<
    DocClient,
    "cloud" | "connectionState" | "onConnectionStateChange"
  >
  readonly url: string
  readonly ticket?: string
  readonly createSocket?: (url: string) => BinarySocket
}

interface PendingJoin {
  readonly resolve: (payload: Uint8Array) => void
  readonly reject: (error: Error) => void
}

interface PendingAck {
  readonly resolve: (seq: number) => void
  readonly reject: (error: Error) => void
}

const BINARY_PEER = { kind: "person", name: "Someone" } as const

export function binaryWsDocsConnection({
  control,
  url,
  ticket,
  createSocket,
}: BinaryWsDocsOptions): DocsConnection {
  const listeners = new Set<DocsListener>()
  const stateHandlers = new Set<(state: ConnectionState) => void>()
  const activeDocs = new Set<string>()
  const snapshots = new Map<string, Uint8Array>()
  const pendingJoins = new Map<string, PendingJoin[]>()
  const pendingAcks = new Map<string, PendingAck[]>()
  let state: ConnectionState = { status: "connected" }

  const setState = (next: ConnectionState) => {
    state = next
    for (const handler of stateHandlers) {
      handler(next)
    }
  }

  const failPending = (reason: string) => {
    const error = new Error(reason)
    for (const queue of pendingJoins.values()) {
      for (const entry of queue) entry.reject(error)
    }
    pendingJoins.clear()
    for (const queue of pendingAcks.values()) {
      for (const entry of queue) entry.reject(error)
    }
    pendingAcks.clear()
    snapshots.clear()
    for (const liveId of activeDocs) {
      for (const listener of listeners) {
        listener.ended(liveId, "reload")
      }
    }
    activeDocs.clear()
  }

  const handleFrame = (frame: SyncFrame) => {
    const { docId, message } = frame
    switch (message.kind) {
      case "sync_step_2": {
        const queue = pendingJoins.get(docId)
        const next = queue?.shift()
        if (queue && queue.length === 0) pendingJoins.delete(docId)
        if (next) {
          next.resolve(message.payload)
        } else if (activeDocs.has(docId)) {
          for (const listener of listeners) {
            listener.changed({
              liveId: docId,
              seq: 0,
              data: message.payload,
              more: false,
              by: BINARY_PEER,
            })
          }
        }
        return
      }
      case "ack": {
        const queue = pendingAcks.get(docId)
        const next = queue?.shift()
        if (queue && queue.length === 0) pendingAcks.delete(docId)
        if (next) {
          next.resolve(Number(message.seq))
        }
        return
      }
      case "update": {
        for (const listener of listeners) {
          listener.changed({
            liveId: docId,
            seq: 0,
            data: message.payload,
            more: false,
            by: BINARY_PEER,
          })
        }
        return
      }
      case "awareness": {
        const here = message.payload.byteLength > 0
        for (const listener of listeners) {
          listener.presence({
            liveId: docId,
            writer: 0,
            by: BINARY_PEER,
            here,
            ...(here ? { at: message.payload } : {}),
          })
        }
        return
      }
      case "presence_left": {
        for (const listener of listeners) {
          listener.presence({
            liveId: docId,
            writer: message.writer,
            by: BINARY_PEER,
            here: false,
          })
        }
        return
      }
      case "sync_step_1":
        return
    }
  }

  const ws: BinaryWsDocClient = createBinaryWsDocClient({
    url,
    ...(ticket !== undefined ? { ticket } : {}),
    ...(createSocket ? { createSocket } : {}),
    onFrame: handleFrame,
    onClose: () => {
      failPending("binary live-docs socket closed")
      setState({ status: "closed", error: new Error("binary live-docs socket closed") })
    },
    onError: () => {
      for (const listener of listeners) {
        listener.unreadable()
      }
    },
  })

  const docs: GatewayDocs = {
    keep: (artifactId, numbers) => control.cloud.keepDoc({ artifactId, numbers }),
    personKey: async () => fromBase64((await control.cloud.getDocPersonKey()).key),
    join: async (artifactId, have): Promise<JoinedDoc> => {
      if (state.status !== "connected") {
        throw new Error("binary live-docs socket is not connected")
      }
      const snapshot = await new Promise<Uint8Array>((resolve, reject) => {
        const queue = pendingJoins.get(artifactId) ?? []
        queue.push({ resolve, reject })
        pendingJoins.set(artifactId, queue)
        ws.join(artifactId, have)
      })
      activeDocs.add(artifactId)
      snapshots.set(artifactId, snapshot)
      return {
        liveId: artifactId,
        writer: 0,
        canWrite: true,
        head: 0,
        parts: 1,
      }
    },
    state: async ({ liveId }) => {
      const held = snapshots.get(liveId)
      snapshots.delete(liveId)
      return held ?? new Uint8Array(0)
    },
    change: async (liveId, update) => {
      if (state.status !== "connected") {
        throw new Error("binary live-docs socket is not connected")
      }
      return new Promise<number>((resolve, reject) => {
        const queue = pendingAcks.get(liveId) ?? []
        queue.push({ resolve, reject })
        pendingAcks.set(liveId, queue)
        ws.sendUpdate(liveId, update)
      })
    },
    presence: async (liveId, at) => {
      if (state.status !== "connected") return
      ws.sendAwareness(liveId, at ?? new Uint8Array(0))
    },
    saveVersion: async () => {
      throw new Error("binary live-docs socket saves no versions")
    },
    leave: async (liveId) => {
      activeDocs.delete(liveId)
      snapshots.delete(liveId)
      if (state.status === "connected") {
        ws.sendAwareness(liveId, new Uint8Array(0))
      }
    },
    follow: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }

  return {
    docs,
    get connectionState() {
      return state
    },
    onConnectionStateChange: (handler) => {
      stateHandlers.add(handler)
      return () => {
        stateHandlers.delete(handler)
      }
    },
  }
}
