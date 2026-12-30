import {
  fromBase64,
  NessaConnectionClosedError,
  Refusal,
  type ConnectionState,
  type DocsListener,
} from "@nessa/client/internal"
import {
  createBinaryWsDocClient,
  type BinarySocket,
  type BinaryWsDocClient,
} from "./binary-ws-client"
import type { SyncErrorCode, SyncFrame } from "./binary-sync-codec"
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

interface JoinedPayload {
  readonly writer: number
  readonly canWrite: boolean
  readonly head: number
  readonly payload: Uint8Array
}

interface PendingJoin {
  readonly resolve: (joined: JoinedPayload) => void
  readonly reject: (error: Error) => void
}

interface PendingAck {
  readonly resolve: (seq: number) => void
  readonly reject: (error: Error) => void
}

const BINARY_PEER = { kind: "person", name: "Someone" } as const

function errorForCode(code: SyncErrorCode): Error {
  const wireCode = code === "not_joined" ? "live_ended" : code
  return new Refusal("docs.binary", wireCode, "no", {
    message: `binary live-docs refused: ${code}`,
    listed: true,
  })
}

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
  let state: ConnectionState = {
    status: "reconnecting",
    attempt: 0,
    error: new NessaConnectionClosedError(1006, "binary live-docs socket connecting"),
  }

  const setState = (next: ConnectionState) => {
    state = next
    for (const handler of stateHandlers) {
      handler(next)
    }
  }

  const failDocPending = (docId: string, error: Error) => {
    const joins = pendingJoins.get(docId)
    if (joins) {
      pendingJoins.delete(docId)
      for (const entry of joins) entry.reject(error)
    }
    const acks = pendingAcks.get(docId)
    if (acks) {
      pendingAcks.delete(docId)
      for (const entry of acks) entry.reject(error)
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
          next.resolve({
            writer: message.writer,
            canWrite: message.canWrite,
            head: Number(message.head),
            payload: message.payload,
          })
        } else if (activeDocs.has(docId)) {
          for (const listener of listeners) {
            listener.changed({
              liveId: docId,
              seq: Number(message.head),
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
            seq: Number(message.seq),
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
            writer: message.writer,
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
      case "ended": {
        activeDocs.delete(docId)
        snapshots.delete(docId)
        failDocPending(docId, errorForCode("live_ended"))
        for (const listener of listeners) {
          listener.ended(docId, message.reason)
        }
        return
      }
      case "error": {
        const error = errorForCode(message.code)
        const joins = pendingJoins.get(docId)
        const nextJoin = joins?.shift()
        if (joins && joins.length === 0) pendingJoins.delete(docId)
        if (nextJoin) {
          nextJoin.reject(error)
          return
        }
        const acks = pendingAcks.get(docId)
        const nextAck = acks?.shift()
        if (acks && acks.length === 0) pendingAcks.delete(docId)
        if (nextAck) {
          nextAck.reject(error)
        }
        return
      }
      case "sync_step_1":
      case "leave":
        return
    }
  }

  const ws: BinaryWsDocClient = createBinaryWsDocClient({
    url,
    ...(ticket !== undefined ? { ticket } : {}),
    ...(createSocket ? { createSocket } : {}),
    onOpen: () => {
      if (state.status !== "closed") {
        setState({ status: "connected" })
      }
    },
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

  if (ws.isOpen) {
    state = { status: "connected" }
  }

  const docs: GatewayDocs = {
    keep: (artifactId, numbers) => control.cloud.keepDoc({ artifactId, numbers }),
    personKey: async () => fromBase64((await control.cloud.getDocPersonKey()).key),
    join: async (artifactId, have): Promise<JoinedDoc> => {
      if (state.status !== "connected") {
        throw new Error("binary live-docs socket is not connected")
      }
      const joined = await new Promise<JoinedPayload>((resolve, reject) => {
        const queue = pendingJoins.get(artifactId) ?? []
        queue.push({ resolve, reject })
        pendingJoins.set(artifactId, queue)
        ws.join(artifactId, have)
      })
      activeDocs.add(artifactId)
      snapshots.set(artifactId, joined.payload)
      return {
        liveId: artifactId,
        writer: joined.writer,
        canWrite: joined.canWrite,
        head: joined.head,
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
      failDocPending(liveId, errorForCode("live_ended"))
      if (state.status === "connected") {
        ws.leave(liveId)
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
