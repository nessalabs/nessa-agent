import { connect, createServer, type Server, type Socket } from "node:net"
import type { FaultProxy } from "./api.ts"
import type { Timer } from "./time.ts"

export type ProxyMode = "open" | "stalled" | "dropped"

export type Direction = "up" | "down"

type Lane<T> = { held: T[] }

export type Connection<T> = {
  readonly id: number
  open: boolean
  readonly lanes: Record<Direction, Lane<T>>
}

export type Delivered<T> = (
  connection: Connection<T>,
  direction: Direction,
  chunk: T,
) => void

export class ProxyCore<T> {
  private readonly delivered: Delivered<T>

  constructor(delivered: Delivered<T> = () => {}) {
    this.delivered = delivered
  }

  mode: ProxyMode = "open"
  delayMs = 0
  readonly connections = new Map<number, Connection<T>>()
  private nextId = 1

  accept(): Connection<T> | undefined {
    if (this.mode === "dropped") return undefined
    const connection: Connection<T> = {
      id: this.nextId++,
      open: true,
      lanes: { up: { held: [] }, down: { held: [] } },
    }
    this.connections.set(connection.id, connection)
    return connection
  }

  received(connection: Connection<T>, direction: Direction, chunk: T): void {
    if (connection.open) connection.lanes[direction].held.push(chunk)
  }

  next(connection: Connection<T>, direction: Direction): T | undefined {
    if (this.mode !== "open" || !connection.open) return undefined
    const lane = connection.lanes[direction]
    const chunk = lane.held.shift()
    if (chunk !== undefined) this.delivered(connection, direction, chunk)
    return chunk
  }

  close(connection: Connection<T>): void {
    connection.open = false
    connection.lanes.up.held.length = 0
    connection.lanes.down.held.length = 0
    this.connections.delete(connection.id)
  }

  stall(): void {
    if (this.mode === "open") this.mode = "stalled"
  }

  drop(): readonly Connection<T>[] {
    this.mode = "dropped"
    const closed = [...this.connections.values()]
    for (const connection of closed) this.close(connection)
    return closed
  }

  heal(): void {
    this.mode = "open"
    this.delayMs = 0
  }
}

type Pipe = {
  readonly client: Socket
  readonly upstream: Socket
  readonly connection: Connection<Buffer>
  readonly pumping: Record<Direction, boolean>
  readonly ended: Record<Direction, boolean>
}

export type RunningProxy = {
  readonly url: string
  readonly controls: FaultProxy
  close(): Promise<void>
}

function drained(socket: Socket, abort: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const done = () => {
      socket.off("drain", done)
      socket.off("close", done)
      abort.removeEventListener("abort", done)
      resolve()
    }
    socket.once("drain", done)
    socket.once("close", done)
    abort.addEventListener("abort", done, { once: true })
  })
}

export async function startFaultProxy(
  target: { readonly host: string; readonly port: number },
  timer: Timer,
): Promise<RunningProxy> {
  const core = new ProxyCore<Buffer>()
  const pipes = new Set<Pipe>()
  const closing = new AbortController()

  const destination = (pipe: Pipe, direction: Direction) =>
    direction === "up" ? pipe.upstream : pipe.client

  const finishLane = (pipe: Pipe, direction: Direction) => {
    if (!pipe.ended[direction] || !pipe.connection.open) return
    if (pipe.connection.lanes[direction].held.length > 0) return
    destination(pipe, direction).end()
  }

  const pump = async (pipe: Pipe, direction: Direction) => {
    if (pipe.pumping[direction]) return
    pipe.pumping[direction] = true
    try {
      const to = destination(pipe, direction)
      for (;;) {
        if (core.mode !== "open" || !pipe.connection.open) return
        if (pipe.connection.lanes[direction].held.length === 0) break
        if (core.delayMs > 0) await timer.sleep(core.delayMs, closing.signal)
        const chunk = core.next(pipe.connection, direction)
        if (chunk === undefined) return
        if (!to.write(chunk)) await drained(to, closing.signal)
      }
      finishLane(pipe, direction)
    } finally {
      pipe.pumping[direction] = false
    }
  }

  const pumpAll = () => {
    for (const pipe of pipes) {
      pipe.client.resume()
      pipe.upstream.resume()
      void pump(pipe, "up")
      void pump(pipe, "down")
    }
  }

  const end = (pipe: Pipe) => {
    if (!pipes.delete(pipe)) return
    core.close(pipe.connection)
    pipe.client.destroy()
    pipe.upstream.destroy()
  }

  const server: Server = createServer({ allowHalfOpen: true }, (client) => {
    const connection = core.accept()
    if (connection === undefined) {
      client.destroy()
      return
    }
    const upstream = connect({
      port: target.port,
      host: target.host,
      allowHalfOpen: true,
    })
    const pipe: Pipe = {
      client,
      upstream,
      connection,
      pumping: { up: false, down: false },
      ended: { up: false, down: false },
    }
    pipes.add(pipe)
    client.on("data", (chunk) => {
      core.received(connection, "up", Buffer.from(chunk))
      if (core.mode !== "open") client.pause()
      void pump(pipe, "up")
    })
    upstream.on("data", (chunk) => {
      core.received(connection, "down", Buffer.from(chunk))
      if (core.mode !== "open") upstream.pause()
      void pump(pipe, "down")
    })
    client.on("end", () => {
      pipe.ended.up = true
      void pump(pipe, "up")
    })
    upstream.on("end", () => {
      pipe.ended.down = true
      void pump(pipe, "down")
    })
    client.on("error", () => end(pipe))
    upstream.on("error", () => end(pipe))
    client.on("close", () => end(pipe))
  })

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve())
  })
  const address = server.address()
  if (typeof address !== "object" || address === null)
    throw new Error("the fault proxy got no port")

  return {
    url: `http://127.0.0.1:${address.port}`,
    controls: {
      delay: async (ms) => {
        if (!Number.isFinite(ms) || ms < 0)
          throw new Error(`a delay is a whole ms count, not ${ms}`)
        core.delayMs = ms
      },
      stall: async () => core.stall(),
      drop: async () => {
        core.drop()
        for (const pipe of [...pipes]) end(pipe)
      },
      heal: async () => {
        core.heal()
        pumpAll()
      },
    },
    close: () =>
      new Promise<void>((resolve) => {
        closing.abort()
        for (const pipe of [...pipes]) end(pipe)
        server.close(() => resolve())
      }),
  }
}
