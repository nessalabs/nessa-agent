import { createServer, connect } from "node:net"
import { once } from "node:events"

export async function chatLink(port, { rttMs, megabits }) {
  const sockets = new Set()
  let online = true
  let connections = 0
  let peakSockets = 0
  const bytes = { toOrigin: 0, fromOrigin: 0 }
  function forward(source, destination, direction) {
    const queued = []
    let inflight = 0
    let free = 0
    let timer
    let ended = false
    function pump() {
      if (destination.destroyed) return
      if (!destination.writableNeedDrain) {
        while (queued.length && queued[0].at <= performance.now()) {
          const { chunk } = queued.shift()
          inflight -= chunk.length
          bytes[direction] += chunk.length
          if (!destination.write(chunk)) break
        }
        if (queued.length && !destination.writableNeedDrain && !timer) {
          timer = setTimeout(
            () => {
              timer = undefined
              pump()
            },
            Math.max(1, Math.ceil(queued[0].at - performance.now())),
          )
        }
      }
      if (ended && !queued.length) destination.end()
      else if (inflight < 256 * 1024 && !destination.writableNeedDrain) source.resume()
    }
    source.on("data", (chunk) => {
      inflight += chunk.length
      if (inflight >= 256 * 1024) source.pause()
      free = Math.max(free, performance.now()) + (chunk.length * 8) / (megabits * 1000)
      queued.push({ chunk, at: free + rttMs / 2 })
      pump()
    })
    destination.on("drain", pump)
    source.once("end", () => {
      ended = true
      pump()
    })
    destination.once("close", () => {
      clearTimeout(timer)
      if (!destination.readableEnded || !destination.writableFinished) source.destroy()
    })
  }
  const server = createServer({ allowHalfOpen: true }, (client) => {
    if (!online) {
      client.destroy()
      return
    }
    connections++
    const origin = connect({ host: "127.0.0.1", port, allowHalfOpen: true })
    for (const socket of [client, origin]) {
      sockets.add(socket)
      socket.setNoDelay(true)
      socket.once("close", () => sockets.delete(socket))
      socket.on("error", () => socket.destroy())
    }
    peakSockets = Math.max(peakSockets, sockets.size)
    forward(client, origin, "toOrigin")
    forward(origin, client, "fromOrigin")
  })
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  return {
    address: "127.0.0.1:" + server.address().port,
    setOnline(value) {
      online = value
      if (!online) for (const socket of sockets) socket.destroy()
    },
    count: () => connections,
    active: () => sockets.size / 2,
    peak: () => Math.ceil(peakSockets / 2),
    bytes: () => ({ ...bytes }),
    async close() {
      for (const socket of sockets) socket.destroy()
      await new Promise((resolve) => server.close(resolve))
    },
  }
}
