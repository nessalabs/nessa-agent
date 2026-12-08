import assert from "node:assert/strict"
import { connect, createServer, type Socket } from "node:net"
import { describe, test } from "node:test"
import {
  ProxyCore,
  startFaultProxy,
  type Connection,
  type Direction,
} from "./fault-proxy.ts"
import { realTimer } from "./time.ts"

type Action =
  | { readonly kind: "accept" }
  | { readonly kind: "send"; readonly connection: number; readonly direction: Direction }
  | {
      readonly kind: "forward"
      readonly connection: number
      readonly direction: Direction
    }
  | { readonly kind: "close"; readonly connection: number }
  | { readonly kind: "stall" }
  | { readonly kind: "drop" }
  | { readonly kind: "heal" }

const DIRECTIONS: readonly Direction[] = ["up", "down"]

const ACTIONS: readonly Action[] = [
  { kind: "accept" },
  { kind: "stall" },
  { kind: "drop" },
  { kind: "heal" },
  ...[0, 1].flatMap((connection) => [
    { kind: "close", connection } as const,
    ...DIRECTIONS.flatMap((direction) => [
      { kind: "send", connection, direction } as const,
      { kind: "forward", connection, direction } as const,
    ]),
  ]),
]

type Run = {
  readonly core: ProxyCore<number>
  readonly opened: Connection<number>[]
  readonly sent: Map<string, number[]>
  readonly delivered: Map<string, number[]>
  counter: number
}

const lane = (connection: Connection<number>, direction: Direction) =>
  `${connection.id}:${direction}`

function apply(run: Run, action: Action): string | undefined {
  const { core } = run
  const before = core.mode
  const deliveredOn = (connection: Connection<number>, direction: Direction) =>
    run.delivered.get(lane(connection, direction)) ?? []
  const deliveredBefore = run.opened.map((connection) =>
    DIRECTIONS.map((direction) => deliveredOn(connection, direction).length),
  )
  switch (action.kind) {
    case "accept": {
      const connection = core.accept()
      if (before === "dropped" && connection !== undefined)
        return "accepted while dropped"
      if (connection !== undefined) run.opened.push(connection)
      break
    }
    case "send": {
      const connection = run.opened[action.connection]
      if (connection === undefined) return undefined
      const chunk = ++run.counter
      core.received(connection, action.direction, chunk)
      if (connection.open) {
        const key = lane(connection, action.direction)
        run.sent.set(key, [...(run.sent.get(key) ?? []), chunk])
      }
      break
    }
    case "forward": {
      const connection = run.opened[action.connection]
      if (connection === undefined) return undefined
      core.next(connection, action.direction)
      break
    }
    case "close": {
      const connection = run.opened[action.connection]
      if (connection !== undefined) core.close(connection)
      break
    }
    case "stall":
      core.stall()
      break
    case "drop":
      core.drop()
      break
    case "heal":
      core.heal()
      break
  }
  for (const [index, connection] of run.opened.entries()) {
    for (const [at, direction] of DIRECTIONS.entries()) {
      const { held } = connection.lanes[direction]
      const delivered = deliveredOn(connection, direction)
      if (
        before === "stalled" &&
        core.mode === "stalled" &&
        delivered.length !== (deliveredBefore[index]?.[at] ?? 0)
      )
        return "delivered while stalled"
      if (!connection.open && delivered.length !== (deliveredBefore[index]?.[at] ?? 0))
        return "delivered after a drop"
      if (connection.open) {
        const expected = run.sent.get(lane(connection, direction)) ?? []
        if (JSON.stringify([...delivered, ...held]) !== JSON.stringify(expected))
          return `lost, repeated or reordered: ${JSON.stringify({ delivered, held, expected })}`
      }
    }
  }
  if (core.mode === "dropped" && run.opened.some((connection) => connection.open))
    return "a connection open while dropped"
  return undefined
}

function explore(
  depth: number,
  prefix: readonly Action[],
  visit: (path: readonly Action[]) => void,
) {
  visit(prefix)
  if (prefix.length === depth) return
  for (const action of ACTIONS) explore(depth, [...prefix, action], visit)
}

describe("fault proxy transitions", () => {
  test("every sequence of five actions keeps bytes in order, holds them while stalled and closes on a drop", () => {
    let sequences = 0
    explore(5, [], (path) => {
      sequences += 1
      const delivered = new Map<string, number[]>()
      const run: Run = {
        core: new ProxyCore<number>((connection, direction, chunk) => {
          const key = lane(connection, direction)
          delivered.set(key, [...(delivered.get(key) ?? []), chunk])
        }),
        opened: [],
        sent: new Map(),
        delivered,
        counter: 0,
      }
      for (const [step, action] of path.entries()) {
        const broken = apply(run, action)
        if (broken !== undefined)
          assert.fail(`${broken} after ${JSON.stringify(path.slice(0, step + 1))}`)
      }
      if (run.core.mode === "open")
        for (const connection of run.opened)
          for (const direction of DIRECTIONS)
            if (connection.open && connection.lanes[direction].held.length > 0)
              assert.notEqual(
                run.core.next(connection, direction),
                undefined,
                "a healed byte did not flow",
              )
    })
    assert.ok(sequences > 500_000)
  })

  test("a drop refuses new connections until heal, and heal clears the delay", () => {
    const core = new ProxyCore<number>()
    core.delayMs = 40
    core.drop()
    assert.equal(core.accept(), undefined)
    core.heal()
    assert.equal(core.delayMs, 0)
    assert.ok(core.accept())
  })
})

function echo(): Promise<{ port: number; close: () => Promise<void> }> {
  const sockets = new Set<Socket>()
  const server = createServer((socket) => {
    sockets.add(socket)
    socket.on("data", (chunk) => socket.write(chunk))
    socket.on("close", () => sockets.delete(socket))
  })
  return new Promise((resolve) =>
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      if (typeof address !== "object" || address === null) throw new Error("no port")
      resolve({
        port: address.port,
        close: () =>
          new Promise<void>((done) => {
            for (const socket of sockets) socket.destroy()
            server.close(() => done())
          }),
      })
    }),
  )
}

function client(url: string): Promise<{ socket: Socket; text: () => string }> {
  const { port } = new URL(url)
  return new Promise((resolve, reject) => {
    let text = ""
    const socket = connect(Number(port), "127.0.0.1", () =>
      resolve({ socket, text: () => text }),
    )
    socket.on("data", (chunk) => {
      text += chunk.toString()
    })
    socket.on("error", reject)
  })
}

async function until(done: () => boolean, ms = 3_000) {
  const timer = realTimer()
  const started = timer.now()
  while (!done()) {
    if (timer.now() - started > ms) throw new Error("condition never held")
    await timer.sleep(5)
  }
}

async function withProxy(
  check: (proxy: Awaited<ReturnType<typeof startFaultProxy>>) => Promise<void>,
) {
  const upstream = await echo()
  const proxy = await startFaultProxy(
    { host: "127.0.0.1", port: upstream.port },
    realTimer(),
  )
  try {
    await check(proxy)
  } finally {
    await proxy.close()
    await upstream.close()
  }
}

function speaker(text: string): Promise<{ port: number; close: () => Promise<void> }> {
  const server = createServer((socket) => socket.end(text))
  return new Promise((resolve) =>
    server.listen(0, "127.0.0.1", () => {
      const address = server.address()
      if (typeof address !== "object" || address === null) throw new Error("no port")
      resolve({
        port: address.port,
        close: () => new Promise<void>((done) => server.close(() => done())),
      })
    }),
  )
}

describe("fault proxy over sockets", () => {
  const timer = realTimer()

  test("[EVALWORLD-011|test|upstream-close-delivers-held] what an upstream sent before it closed still reaches the client, delayed or after a stall", async () => {
    const upstream = await speaker("hello")
    const proxy = await startFaultProxy({ host: "127.0.0.1", port: upstream.port }, timer)
    try {
      await proxy.controls.delay(100)
      const delayed = await client(proxy.url)
      await until(() => delayed.text() === "hello")
      await proxy.controls.heal()
      await proxy.controls.stall()
      const stalled = await client(proxy.url)
      await timer.sleep(100)
      assert.equal(stalled.text(), "")
      await proxy.controls.heal()
      await until(() => stalled.text() === "hello")
      await until(() => stalled.socket.readableEnded)
    } finally {
      await proxy.close()
      await upstream.close()
    }
  })

  test("[EVALWORLD-011|test|stall-then-heal-delivers-in-order] stalled, the proxy holds every byte; healed, it sends them in order", () =>
    withProxy(async (proxy) => {
      const one = await client(proxy.url)
      one.socket.write("a")
      await until(() => one.text() === "a")
      await proxy.controls.stall()
      one.socket.write("b")
      one.socket.write("c")
      await timer.sleep(100)
      assert.equal(one.text(), "a")
      await proxy.controls.heal()
      await until(() => one.text() === "abc")
      one.socket.destroy()
    }))

  test("[EVALWORLD-011|test|delay-keeps-order] delayed, each chunk waits and order is kept", () =>
    withProxy(async (proxy) => {
      const one = await client(proxy.url)
      await proxy.controls.delay(30)
      const started = timer.now()
      for (const letter of "defg") one.socket.write(letter)
      await until(() => one.text() === "defg")
      assert.ok(timer.now() - started >= 30)
      one.socket.destroy()
    }))

  test("[EVALWORLD-011|test|drop-refuses-until-heal] dropped, the proxy closes every connection and refuses new ones until healed", () =>
    withProxy(async (proxy) => {
      const one = await client(proxy.url)
      await proxy.controls.drop()
      await until(() => one.socket.destroyed)
      const refused = await client(proxy.url)
      await until(() => refused.socket.destroyed)
      await proxy.controls.heal()
      const two = await client(proxy.url)
      two.socket.write("h")
      await until(() => two.text() === "h")
      two.socket.destroy()
    }))
})
