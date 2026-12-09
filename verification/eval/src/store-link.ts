import { connect, createServer, type Server, type Socket } from "node:net"
import { pathToFileURL } from "node:url"

export type Upstream = {
  readonly host: string
  readonly port: number
}

export type StoreLink = {
  close(): Promise<void>
}

export function startStoreLink(
  listenPort: number,
  upstream: Upstream,
): Promise<StoreLink> {
  const sockets = new Set<Socket>()
  let closed = false
  const server = createServer((client) => {
    if (closed) {
      client.destroy()
      return
    }
    const remote = connect({ port: upstream.port, host: upstream.host, noDelay: true })
    client.setNoDelay(true)
    const drop = (socket: Socket) => {
      sockets.delete(socket)
      socket.destroy()
    }
    sockets.add(client)
    sockets.add(remote)
    client.on("error", () => drop(client))
    remote.on("error", () => drop(remote))
    client.on("close", () => drop(remote))
    remote.on("close", () => drop(client))
    remote.on("connect", () => {
      if (closed || client.destroyed || remote.destroyed) {
        drop(client)
        drop(remote)
        return
      }
      client.pipe(remote)
      remote.pipe(client)
    })
  })
  return new Promise((resolve, reject) => {
    server.once("error", reject)
    server.listen(listenPort, "127.0.0.1", () => {
      resolve({
        close: () => {
          closed = true
          return closeLink(server, sockets)
        },
      })
    })
  })
}

function closeLink(server: Server, sockets: Set<Socket>): Promise<void> {
  for (const socket of sockets) socket.destroy()
  sockets.clear()
  return new Promise((resolve, reject) => {
    server.close((error) => (error === undefined ? resolve() : reject(error)))
  })
}

export function portRefuses(port: number, abort: AbortSignal): Promise<boolean> {
  return new Promise((resolve) => {
    if (abort.aborted) {
      resolve(false)
      return
    }
    const socket = connect({ host: "127.0.0.1", port })
    const finish = (refused: boolean) => {
      abort.removeEventListener("abort", onAbort)
      socket.destroy()
      resolve(refused)
    }
    const onAbort = () => finish(false)
    abort.addEventListener("abort", onAbort, { once: true })
    socket.once("connect", () => finish(false))
    socket.once("error", () => finish(true))
  })
}

async function main() {
  const [listenPort, host, upstreamPort] = process.argv.slice(2)
  if (listenPort === undefined || host === undefined || upstreamPort === undefined) {
    process.stderr.write(
      "usage: store-link.ts <listen port> <upstream host> <upstream port>\n",
    )
    process.exit(2)
  }
  const link = await startStoreLink(Number(listenPort), {
    host,
    port: Number(upstreamPort),
  })
  process.stdout.write("listening\n")
  let closing = false
  const stop = () => {
    if (closing) return
    closing = true
    link.close().then(
      () => process.exit(0),
      (error: unknown) => {
        process.stderr.write(`${String(error)}\n`)
        process.exit(1)
      },
    )
  }
  process.on("SIGTERM", stop)
  process.on("SIGINT", stop)
}

if (
  process.argv[1] !== undefined &&
  import.meta.url === pathToFileURL(process.argv[1]).href
)
  await main()
