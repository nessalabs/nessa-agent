import { createServer, type IncomingMessage } from "node:http"
import type { AddressInfo } from "node:net"
import type { Duplex } from "node:stream"
import { afterEach } from "vitest"
import { WebSocketServer, type WebSocket as ServerSocket } from "ws"
import { FakeWire } from "../ports/testing/fake-wire.js"
import { wireContract } from "../ports/testing/wire-contract.js"
import { systemClock } from "./system-clock.js"
import { WebSocketWire } from "./web-socket-wire.js"

const cleanups: (() => Promise<void>)[] = []
afterEach(async () => {
  await Promise.all(cleanups.splice(0).map((cleanup) => cleanup()))
})

wireContract("[CALL-008|test|fake-wire] The fake wire", async () => {
  const wire = new FakeWire()
  return {
    wire,
    far: {
      accept: async () => wire.accept(),
      refuse: async () => wire.drop(),
      received: () => wire.sent,
      say: (text) => wire.say(text),
      drop: (code, reason) => wire.drop(code, reason),
    },
  }
})

wireContract("[CALL-008|test|web-socket] The WebSocket", async () => {
  type Upgrade = { request: IncomingMessage; stream: Duplex; head: Buffer }
  const http = createServer()
  const server = new WebSocketServer({ noServer: true })
  const asked = new Promise<Upgrade>((resolve) =>
    http.once("upgrade", (request, stream, head) => {
      stream.on("error", () => {})
      resolve({ request, stream, head })
    }),
  )
  await new Promise<void>((resolve) => http.listen(0, "127.0.0.1", resolve))
  cleanups.push(async () => {
    for (const client of server.clients) client.terminate()
    http.closeAllConnections()
    await new Promise((resolve) => http.close(resolve))
  })
  const { port } = http.address() as AddressInfo
  const wire = new WebSocketWire(new WebSocket(`ws://127.0.0.1:${port}`), systemClock)
  const received: string[] = []
  let socket: ServerSocket | undefined
  return {
    wire,
    far: {
      accept: async () => {
        const { request, stream, head } = await asked
        await new Promise<void>((resolve) =>
          server.handleUpgrade(request, stream, head, (made) => {
            socket = made
            made.on("message", (data) => received.push(String(data)))
            resolve()
          }),
        )
      },
      refuse: async () => {
        const { stream } = await asked
        stream.end("HTTP/1.1 503 Service Unavailable\r\nConnection: close\r\n\r\n")
      },
      received: () => received,
      say: (text) => socket?.send(text),
      drop: (code, reason) => socket?.close(code, reason),
    },
  }
})
