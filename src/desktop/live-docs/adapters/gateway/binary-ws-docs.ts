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
  readonly saveVersion?: (liveId: string) => Promise<number>
}

interface JoinedPayload {
  readonly writer: number
  readonly canWrite: boolean
  readonly head: number
  readonly payload: Uint8Array
}

type PendingOp =
  | {
      readonly kind: "join"
      readonly resolve: (joined: JoinedPayload) => void
      readonly reject: (error: Error) => void
      cancelled: boolean
    }
  | {
      readonly kind: "change"
      readonly resolve: (seq: number) => void
      readonly reject: (error: Error) => void
      cancelled: boolean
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
  saveVersion,
}: BinaryWsDocsOptions): DocsConnection {
  const listeners = new Set<DocsListener>()
  const stateHandlers = new Set<(state: ConnectionState) => void>()
  const activeDocs = new Set<string>()
  const snapshots = new Map<string, Uint8Array>()
  const pendingOps = new Map<string, PendingOp[]>()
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

  const enqueueOp = (docId: string, op: PendingOp) => {
    const queue = pendingOps.get(docId) ?? []
    queue.push(op)
    pendingOps.set(docId, queue)
  }

  const shiftOp = (docId: string, kind?: PendingOp["kind"]): PendingOp | undefined => {
    const queue = pendingOps.get(docId)
    if (!queue || queue.length === 0) return undefined
    if (kind !== undefined && queue[0]?.kind !== kind) return undefined
    const next = queue.shift()
    if (queue.length === 0) pendingOps.delete(docId)
    return next
  }

  const cancelDocPending = (docId: string, error: Error) => {
    const queue = pendingOps.get(docId)
    if (!queue) return
    for (const entry of queue) {
      if (!entry.cancelled) {
        entry.cancelled = true
        entry.reject(error)
      }
    }
  }

  const failPending = (reason: string) => {
    const error = new Error(reason)
    for (const queue of pendingOps.values()) {
      for (const entry of queue) {
        if (!entry.cancelled) {
          entry.cancelled = true
          entry.reject(error)
        }
      }
    }
    pendingOps.clear()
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
        const next = shiftOp(docId, "join")
        if (next && next.kind === "join") {
          if (!next.cancelled) {
            next.resolve({
              writer: message.writer,
              canWrite: message.canWrite,
              head: Number(message.head),
              payload: message.payload,
            })
          }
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
        const next = shiftOp(docId, "change")
        if (next && next.kind === "change" && !next.cancelled) {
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
        cancelDocPending(docId, errorForCode("live_ended"))
        for (const listener of listeners) {
          listener.ended(docId, message.reason)
        }
        return
      }
      case "error": {
        const next = shiftOp(docId)
        if (next && !next.cancelled) {
          next.reject(errorForCode(message.code))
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
        ws.join(artifactId, have)
        enqueueOp(artifactId, { kind: "join", resolve, reject, cancelled: false })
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
        ws.sendUpdate(liveId, update)
        enqueueOp(liveId, { kind: "change", resolve, reject, cancelled: false })
      })
    },
    presence: async (liveId, at) => {
      if (state.status !== "connected") return
      ws.sendAwareness(liveId, at ?? new Uint8Array(0))
    },
    saveVersion: async (liveId) => {
      if (!saveVersion) {
        throw new Refusal("docs.binary", "not_supported", "no", {
          message: "binary live-docs socket has no saveVersion handler",
          listed: true,
        })
      }
      return saveVersion(liveId)
    },
    leave: async (liveId) => {
      activeDocs.delete(liveId)
      snapshots.delete(liveId)
      cancelDocPending(liveId, errorForCode("live_ended"))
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
    close: () => {
      ws.close()
    },
  }
}
