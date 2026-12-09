import assert from "node:assert/strict"
import { connect, createServer } from "node:net"
import { test } from "node:test"
import { freePort } from "./gateway-env.ts"
import { portRefuses, startStoreLink } from "./store-link.ts"
import { realTimer } from "./time.ts"

test("[EVALWORLD-017|test|link-cut-drops-the-connection] closing the store link ends an open connection and refuses the next one", async () => {
  const upstream = createServer((socket) => socket.pipe(socket))
  const upstreamPort = await new Promise<number>((resolve, reject) => {
    upstream.once("error", reject)
    upstream.listen(0, "127.0.0.1", () => {
      const address = upstream.address()
      if (address === null || typeof address === "string") {
        reject(new Error("the upstream did not bind a port"))
        return
      }
      resolve(address.port)
    })
  })
  const listen = await freePort()
  const link = await startStoreLink(listen, { host: "127.0.0.1", port: upstreamPort })
  try {
    const client = connect(listen, "127.0.0.1")
    const echoed = await new Promise<string>((resolve, reject) => {
      client.once("error", reject)
      client.once("data", (chunk) => resolve(chunk.toString("utf8")))
      client.write("ping")
    })
    assert.equal(echoed, "ping")
    const closed = new Promise<void>((resolve) => client.once("close", () => resolve()))
    await link.close()
    await Promise.race([
      closed,
      realTimer()
        .sleep(500)
        .then(() => {
          throw new Error("the open connection stayed up after the link closed")
        }),
    ])
    await new Promise<void>((resolve, reject) => {
      const again = connect(listen, "127.0.0.1")
      again.once("connect", () => {
        again.destroy()
        reject(new Error("a new connection reached the closed link"))
      })
      again.once("error", () => resolve())
    })
  } finally {
    await link.close().catch(() => undefined)
    await new Promise<void>((resolve) => upstream.close(() => resolve()))
  }
})

test("portRefuses is false while something listens and true once it is gone", async () => {
  const port = await freePort()
  const server = createServer()
  await new Promise<void>((resolve) => server.listen(port, "127.0.0.1", () => resolve()))
  const open = new AbortController()
  assert.equal(await portRefuses(port, open.signal), false)
  await new Promise<void>((resolve) => server.close(() => resolve()))
  const shut = new AbortController()
  assert.equal(await portRefuses(port, shut.signal), true)
})

test("[EVALWORLD-017|test|link-adds-no-delay] a request written in two parts crosses the link without waiting on the upstream's delayed acknowledgement", async () => {
  const ROUNDS = 40
  const upstream = createServer((socket) => {
    socket.setNoDelay(true)
    let held = 0
    socket.on("data", (chunk) => {
      held += chunk.length
      for (; held >= 2; held -= 2) socket.write("k")
    })
  })
  const upstreamPort = await new Promise<number>((resolve, reject) => {
    upstream.once("error", reject)
    upstream.listen(0, "127.0.0.1", () => {
      const address = upstream.address()
      if (address === null || typeof address === "string") {
        reject(new Error("the upstream did not bind a port"))
        return
      }
      resolve(address.port)
    })
  })
  const listen = await freePort()
  const link = await startStoreLink(listen, { host: "127.0.0.1", port: upstreamPort })
  const client = connect({ port: listen, host: "127.0.0.1", noDelay: true })
  const timer = realTimer()
  try {
    await new Promise<void>((resolve, reject) => {
      client.once("error", reject)
      client.once("connect", () => resolve())
    })
    let answered: (() => void) | undefined
    client.on("data", () => answered?.())
    const started = timer.now()
    for (let round = 0; round < ROUNDS; round += 1) {
      const whole = new Promise<void>((resolve) => {
        answered = resolve
      })
      client.write("a")
      await timer.sleep(2)
      client.write("b")
      await whole
    }
    const perRound = (timer.now() - started) / ROUNDS
    assert.ok(
      perRound < 20,
      `a round trip through the link took ${perRound.toFixed(1)} ms; a link that leaves Nagle on waits about 40 for an acknowledgement`,
    )
  } finally {
    client.destroy()
    await link.close()
    await new Promise<void>((resolve) => upstream.close(() => resolve()))
  }
})

test("[EVALWORLD-017|test|link-adds-no-delay] an answer the upstream writes in two parts crosses the link without waiting on the client's delayed acknowledgement", async () => {
  const ROUNDS = 40
  const timer = realTimer()
  const upstream = createServer((socket) => {
    socket.setNoDelay(true)
    socket.on("data", () => {
      socket.write("x")
      void timer.sleep(2).then(() => socket.write("y"))
    })
  })
  const upstreamPort = await new Promise<number>((resolve, reject) => {
    upstream.once("error", reject)
    upstream.listen(0, "127.0.0.1", () => {
      const address = upstream.address()
      if (address === null || typeof address === "string") {
        reject(new Error("the upstream did not bind a port"))
        return
      }
      resolve(address.port)
    })
  })
  const listen = await freePort()
  const link = await startStoreLink(listen, { host: "127.0.0.1", port: upstreamPort })
  const client = connect({ port: listen, host: "127.0.0.1", noDelay: true })
  try {
    await new Promise<void>((resolve, reject) => {
      client.once("error", reject)
      client.once("connect", () => resolve())
    })
    let owed = 0
    let answered: (() => void) | undefined
    client.on("data", (chunk) => {
      owed -= chunk.length
      if (owed <= 0) answered?.()
    })
    const started = timer.now()
    for (let round = 0; round < ROUNDS; round += 1) {
      owed = 2
      const whole = new Promise<void>((resolve) => {
        answered = resolve
      })
      client.write("q")
      await whole
    }
    const perRound = (timer.now() - started) / ROUNDS
    assert.ok(
      perRound < 20,
      `a round trip through the link took ${perRound.toFixed(1)} ms; a link that leaves Nagle on waits about 40 for an acknowledgement`,
    )
  } finally {
    client.destroy()
    await link.close()
    await new Promise<void>((resolve) => upstream.close(() => resolve()))
  }
})
