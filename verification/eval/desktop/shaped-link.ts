import { connect, createServer, type AddressInfo, type Socket } from "node:net"
import { realTimer } from "../src/time.ts"

const WINDOW_BYTES = 256 * 1024

export type ShapedLink = {
  readonly url: string
  connections(): number
  close(): Promise<void>
}

export async function shapedLink(
  target: string,
  shape: { readonly roundTripMs: number; readonly megabits: number },
): Promise<ShapedLink> {
  const { hostname, port } = new URL(target)
  const timer = realTimer()
  const closing = new AbortController()
  const sockets = new Set<Socket>()
  let connections = 0

  const forward = async (from: Socket, to: Socket) => {
    const held: { readonly chunk: Buffer; readonly at: number }[] = []
    let bytes = 0
    let free = 0
    let ended = false
    let wake = () => {}
    from.on("data", (chunk: Buffer) => {
      bytes += chunk.length
      if (bytes >= WINDOW_BYTES) from.pause()
      free = Math.max(free, timer.now()) + (chunk.length * 8) / (shape.megabits * 1000)
      held.push({ chunk, at: free + shape.roundTripMs / 2 })
      wake()
    })
    from.once("end", () => {
      ended = true
      wake()
    })
    from.once("close", () => wake())
    while (!to.destroyed && !closing.signal.aborted) {
      const next = held[0]
      if (next === undefined) {
        if (ended) return void to.end()
        if (from.destroyed) return void to.destroy()
        await new Promise<void>((resolve) => (wake = resolve))
        continue
      }
      const early = next.at - timer.now()
      if (early > 0) {
        await timer.sleep(early, closing.signal)
        continue
      }
      held.shift()
      bytes -= next.chunk.length
      if (bytes < WINDOW_BYTES) from.resume()
      if (!to.write(next.chunk))
        await new Promise<void>((resolve) => {
          to.once("drain", resolve)
          to.once("close", resolve)
        })
    }
  }

  const server = createServer({ allowHalfOpen: true }, (client) => {
    connections += 1
    const origin = connect({ host: hostname, port: Number(port), allowHalfOpen: true })
    for (const [socket, other] of [
      [client, origin],
      [origin, client],
    ]) {
      sockets.add(socket)
      socket.setNoDelay(true)
      socket.on("error", () => socket.destroy())
      socket.once("close", () => {
        sockets.delete(socket)
        if (socket.errored) other.destroy()
      })
    }
    void forward(client, origin)
    void forward(origin, client)
  })
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", resolve)
  })
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    connections: () => connections,
    close: () => {
      closing.abort()
      for (const socket of sockets) socket.destroy()
      return new Promise((resolve) => server.close(() => resolve()))
    },
  }
}
