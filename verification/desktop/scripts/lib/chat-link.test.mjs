import { test } from "node:test"
import assert from "node:assert/strict"
import { createServer, connect } from "node:net"
import { once } from "node:events"
import { randomBytes } from "node:crypto"
import { chatLink } from "./chat-link.mjs"

test("the shaped duplex link passes a large ordered reply after a request half-close", async () => {
  const body = randomBytes(700000)
  const server = createServer({ allowHalfOpen: true }, (s) => {
    const chunks = []
    s.on("data", (chunk) => chunks.push(chunk))
    s.on("end", () => s.end(Buffer.concat(chunks)))
  })
  server.listen(0, "127.0.0.1")
  await once(server, "listening")
  const link = await chatLink(server.address().port, { rttMs: 20, megabits: 100 })
  try {
    const socket = connect(Number(link.address.split(":")[1]), "127.0.0.1")
    const start = performance.now()
    socket.end(body)
    const chunks = []
    for await (const chunk of socket) chunks.push(chunk)
    assert.equal(Buffer.concat(chunks).length, body.length)
    assert.ok(Buffer.concat(chunks).equals(body))
    assert.ok(performance.now() - start >= 20)
    assert.equal(link.count(), 1)
  } finally {
    await link.close()
    await new Promise((resolve) => server.close(resolve))
  }
})
