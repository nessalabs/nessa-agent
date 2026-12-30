import {
  decodeSyncFrame,
  encodeSyncFrame,
  type SyncFrame,
  type SyncMessage,
} from "./binary-sync-codec"

export interface BinarySocket {
  readonly readyState: number
  binaryType: string
  send(data: string | Uint8Array): void
  close(code?: number, reason?: string): void
  addEventListener(type: "open", listener: () => void): void
  addEventListener(type: "message", listener: (event: { data: unknown }) => void): void
  addEventListener(type: "close", listener: () => void): void
  addEventListener(type: "error", listener: () => void): void
}

export interface BinaryWsClientOptions {
  readonly url: string
  readonly ticket?: string
  readonly createSocket?: (url: string) => BinarySocket
  readonly onOpen?: () => void
  readonly onFrame: (frame: SyncFrame) => void
  readonly onClose?: () => void
  readonly onError?: (reason: string) => void
}

export interface BinaryWsDocClient {
  readonly isOpen: boolean
  join(docId: string, stateVector?: Uint8Array): void
  sendUpdate(docId: string, update: Uint8Array): void
  sendAwareness(docId: string, awareness: Uint8Array): void
  leave(docId: string): void
  close(): void
}

const SOCKET_OPEN = 1

export function createBinaryWsDocClient(
  options: BinaryWsClientOptions,
): BinaryWsDocClient {
  const createSocket =
    options.createSocket ??
    ((url: string) => new WebSocket(url) as unknown as BinarySocket)
  const socket = createSocket(options.url)
  socket.binaryType = "arraybuffer"

  const queued: Uint8Array[] = []
  let closed = false

  const flush = () => {
    if (closed || socket.readyState !== SOCKET_OPEN) return
    while (queued.length > 0) {
      const next = queued.shift()
      if (next) socket.send(next)
    }
  }

  const sendMessage = (docId: string, message: SyncMessage) => {
    if (closed) return
    const encoded = encodeSyncFrame({ docId, message })
    if (socket.readyState === SOCKET_OPEN) {
      socket.send(encoded)
    } else {
      queued.push(encoded)
    }
  }

  socket.addEventListener("open", () => {
    if (closed) return
    if (options.ticket) {
      socket.send(options.ticket)
    }
    flush()
    options.onOpen?.()
  })

  socket.addEventListener("message", (event) => {
    if (closed) return
    let bytes: Uint8Array | undefined
    if (event.data instanceof ArrayBuffer) {
      bytes = new Uint8Array(event.data)
    } else if (event.data instanceof Uint8Array) {
      bytes = event.data
    }
    if (!bytes) {
      options.onError?.("unexpected_non_binary_frame")
      return
    }
    const decoded = decodeSyncFrame(bytes)
    if (!decoded.ok) {
      options.onError?.(decoded.error)
      return
    }
    options.onFrame(decoded.frame)
  })

  socket.addEventListener("close", () => {
    if (closed) return
    closed = true
    queued.length = 0
    options.onClose?.()
  })

  socket.addEventListener("error", () => {
    options.onError?.("socket_error")
  })

  return {
    get isOpen() {
      return !closed && socket.readyState === SOCKET_OPEN
    },
    join(docId, stateVector = new Uint8Array(0)) {
      sendMessage(docId, { kind: "sync_step_1", payload: stateVector })
    },
    sendUpdate(docId, update) {
      sendMessage(docId, { kind: "update", seq: 0n, payload: update })
    },
    sendAwareness(docId, awareness) {
      sendMessage(docId, { kind: "awareness", writer: 0, payload: awareness })
    },
    leave(docId) {
      sendMessage(docId, { kind: "leave" })
    },
    close() {
      if (closed) return
      closed = true
      queued.length = 0
      socket.close(1000, "client_closed")
    },
  }
}
