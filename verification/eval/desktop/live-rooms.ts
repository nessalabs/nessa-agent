import type { IncomingMessage } from "node:http"
import type { Duplex } from "node:stream"
import type { WebSocket } from "ws"
import { cloudUser } from "./stand-in-cloud.ts"

type Change = { readonly requestId: string; readonly data: string }
type Uploaded = { readonly digest: string; readonly bytes: number }
type Saved = {
  readonly requestId: string
  readonly through: number
  readonly content: Uploaded
  readonly key: object | null
}
type Room = {
  joins: number
  head: number
  changes: Change[]
  saved: Saved | null
  readonly uploads: Map<string, Buffer>
  readonly lines: Set<WebSocket>
}

const LIMITS = { changeBytes: 262_144, signalBytes: 16_384, signalsPerSecond: 20 }
const OWNER = { kind: "account", account: cloudUser }

export type LiveRooms = {
  open(
    room: string,
    page: () => object,
    request: IncomingMessage,
    socket: Duplex,
    head: Buffer,
  ): void
  joins(room: string): number
  joined(room: string): number
  text(room: string): string
  changes(room: string): number
  upload(room: string, digest: string, bytes: Buffer): Uploaded
  uploaded(room: string, digest: string): Buffer | undefined
  replace(room: string, saved: Omit<Saved, "through">): void
  close(): void
}

export async function startLiveRooms(now: () => number): Promise<LiveRooms> {
  const { WebSocketServer } = await import("ws")
  const server = new WebSocketServer({ noServer: true })
  const rooms = new Map<string, Room>()
  const roomOf = (room: string): Room => {
    const known = rooms.get(room) ?? {
      joins: 0,
      head: 0,
      changes: [],
      saved: null,
      uploads: new Map(),
      lines: new Set(),
    }
    rooms.set(room, known)
    return known
  }

  const joined = (line: WebSocket, room: string, page: object) => {
    const { changes, head, saved, lines } = roomOf(room)
    lines.add(line)
    line.on("close", () => lines.delete(line))
    const first = head - changes.length
    const you = `connection_${String(++roomOf(room).joins).padStart(32, "0")}`
    const tell = (message: object) => line.send(JSON.stringify(message))
    tell({
      kind: "joined",
      you,
      page,
      role: "owner",
      saved,
      startOver: false,
      after: first,
      head,
      people: [],
      host: null,
      limits: LIMITS,
    })
    changes.forEach(({ requestId, data }, index) =>
      tell({
        kind: "change",
        order: first + index + 1,
        atMs: now(),
        requestId,
        by: OWNER,
        agent: null,
        part: "content",
        content: { kind: "open", data },
      }),
    )
  }

  const serve = (line: WebSocket, room: string, page: () => object) => {
    line.on("message", (raw) => {
      const message = JSON.parse(raw.toString())
      if (message.kind === "join") return joined(line, room, page())
      if (message.kind !== "change") return
      const held = roomOf(room)
      const { requestId } = message
      const known = held.changes.findIndex((each) => each.requestId === requestId)
      const first = held.head - held.changes.length
      if (known < 0) {
        held.changes.push({
          requestId,
          data: String(message.content.data ?? message.content.sealed),
        })
        held.head += 1
      }
      const order = known < 0 ? held.head : first + known + 1
      line.send(JSON.stringify({ kind: "placed", requestId, order, atMs: now() }))
    })
  }

  return {
    open: (room, page, request, socket, head) =>
      server.handleUpgrade(request, socket, head, (line) => serve(line, room, page)),
    joins: (room) => roomOf(room).joins,
    joined: (room) => roomOf(room).lines.size,
    text: (room) => {
      const { changes, saved, uploads } = roomOf(room)
      const parts = changes.map(({ data }) => Buffer.from(data, "base64url"))
      const start = saved === null ? undefined : uploads.get(saved.content.digest)
      return Buffer.concat([start ?? Buffer.alloc(0), ...parts]).toString("utf8")
    },
    changes: (room) => roomOf(room).changes.length,
    upload: (room, digest, bytes) => {
      roomOf(room).uploads.set(digest, bytes)
      return { digest, bytes: bytes.length }
    },
    uploaded: (room, digest) => roomOf(room).uploads.get(digest),
    replace: (room, content) => {
      const held = roomOf(room)
      held.head += 1
      held.changes = []
      held.saved = { ...content, through: held.head }
      for (const line of held.lines) line.terminate()
    },
    close: () => {
      for (const line of server.clients) line.terminate()
      server.close()
    },
  }
}
