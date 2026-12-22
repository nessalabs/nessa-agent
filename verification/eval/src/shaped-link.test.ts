import assert from "node:assert/strict"
import { connect, createServer, type AddressInfo } from "node:net"
import { test } from "node:test"
import { shapedLink } from "./shaped-link.ts"

async function throughLink(
  bytes: Buffer,
  shape: { readonly roundTripMs: number; readonly megabits: number },
) {
  const echo = createServer((socket) => socket.pipe(socket))
  await new Promise<void>((resolve) => echo.listen(0, "127.0.0.1", resolve))
  const link = await shapedLink(
    `http://127.0.0.1:${(echo.address() as AddressInfo).port}`,
    shape,
  )
  try {
    const started = performance.now()
    const socket = connect({ host: "127.0.0.1", port: Number(new URL(link.url).port) })
    const back: Buffer[] = []
    socket.on("data", (chunk: Buffer) => back.push(chunk))
    socket.end(bytes)
    await new Promise((resolve) => socket.once("close", resolve))
    return {
      back: Buffer.concat(back),
      ms: performance.now() - started,
      connections: link.connections(),
    }
  } finally {
    await link.close()
    echo.close()
  }
}

test("a small message takes one round trip and arrives whole", async () => {
  const sent = Buffer.from("hello")
  const { back, ms, connections } = await throughLink(sent, {
    roundTripMs: 100,
    megabits: 10,
  })
  assert.deepEqual(back, sent)
  assert.equal(connections, 1)
  assert.ok(ms >= 98, `${ms} ms is less than the round trip`)
})

test("more than the window crosses in order, no faster than the bandwidth", async () => {
  const sent = Buffer.alloc(600_000, "0123456789abcdef")
  const { back, ms } = await throughLink(sent, { roundTripMs: 0, megabits: 20 })
  assert.ok(back.equals(sent))
  assert.ok(ms >= 235, `${ms} ms is faster than 600 kB at 20 Mbit/s`)
})
