import { expect, it } from "vitest"
import type { ProductSessionReady } from "../protocol/product-types.js"
import { connectionContract } from "../ports/testing/connection-contract.js"
import { FakeConnection, home } from "../ports/testing/fake-connection.js"
import { countedIds } from "../ports/testing/counted-ids.js"
import { FakeWire } from "../ports/testing/fake-wire.js"
import { ManualClock } from "../ports/testing/manual-clock.js"
import { WireSession } from "../transport/wire-session.js"
import { CallFailed } from "./call-errors.js"
import { Calls } from "./calls.js"
import { NessaClientConfig } from "./client-config.js"
import { ManagedSession, type ConnectedSession } from "./managed-session.js"
import { wait } from "./wait.js"

type Methods = {
  "group.rename": {
    params: { name: string }
    requestId: true
    result: unknown
  }
}
type Request = { id: string; method: string; params: { requestId: string } }

const ready = {
  gatewayId: "gateway",
  organizationId: "organization",
  principalId: "person",
} as ProductSessionReady

function fixture(
  options: { reconnect?: boolean; next?: Partial<ProductSessionReady> } = {},
) {
  const clock = new ManualClock()
  const ids = countedIds()
  const wires: FakeWire[] = []
  const connect = (as: Partial<ProductSessionReady> = {}): ConnectedSession => {
    const wire = new FakeWire()
    wire.accept()
    wires.push(wire)
    return {
      wire: new WireSession(wire, { clock, newRunId: ids.runId }),
      ready: { ...ready, ...as },
      profile: "product",
      url: "ws://127.0.0.1:7421/session",
    }
  }
  const session = new ManagedSession(
    connect(),
    new NessaClientConfig({
      reconnect: { enabled: options.reconnect ?? true, jitter: false },
    }),
    async () => connect(options.next),
    { wait: (ms, signal) => wait(clock, ms, signal), random: () => 0 },
  )
  const calls = new Calls<Methods>({
    connection: session,
    clock,
    ids,
    rules: { "group.rename": { changes: true, repeat: "remembered", requestId: true } },
    sharedRefusals: [],
    timeoutMs: 30_000,
    longestWait: () => undefined,
    readAnswer: (_method, payload) => payload,
  })
  const settle = async () => {
    for (let turn = 0; turn < 20; turn++) await Promise.resolve()
  }
  return {
    clock,
    session,
    wires,
    rename: () => calls.request("group.rename", { name: "New" }),
    reconnected: async () => {
      await clock.advance(250)
      await settle()
    },
    asked: (wire: number) => wires[wire].sent.map((text) => JSON.parse(text) as Request),
  }
}

const failed = (call: Promise<unknown>) =>
  call.then(
    () => undefined,
    (error: unknown) => error,
  )

it("repeats a call on the connection that replaces the lost one", async () => {
  const { clock, wires, rename, reconnected, asked, session } = fixture()
  const renamed = rename()
  wires[0].drop()
  await reconnected()
  expect(session.state.status).toBe("connected")
  const [first] = asked(0)
  const [second] = asked(1)
  expect(second.params).toEqual(first.params)
  expect(second.id).not.toBe(first.id)
  wires[1].say(
    JSON.stringify({ type: "res", id: second.id, ok: true, payload: { ok: 1 } }),
  )
  await expect(renamed).resolves.toEqual({ ok: 1 })
  expect(clock.waiting).toBe(0)
})

it("watches the connection once at a time, and not at all when done", async () => {
  const { session, wires, rename, reconnected, asked } = fixture()
  const onChange = session.onChange.bind(session)
  let watching = 0
  session.onChange = (handler) => {
    watching += 1
    const stop = onChange(handler)
    let stopped = false
    return () => {
      if (!stopped) watching -= 1
      stopped = true
      stop()
    }
  }
  const renamed = rename()
  for (const lost of [0, 1]) {
    wires[lost].drop()
    expect(watching).toBe(1)
    await reconnected()
    expect(watching).toBe(0)
  }
  const { id } = asked(2)[0]
  wires[2].say(JSON.stringify({ type: "res", id, ok: true, payload: {} }))
  await expect(renamed).resolves.toEqual({})
  expect(watching).toBe(0)
})

it("fails when the connection that comes back is another person's", async () => {
  const { wires, rename, reconnected, asked } = fixture({
    next: { principalId: "other" },
  })
  const renamed = failed(rename())
  wires[0].drop()
  await reconnected()
  expect(await renamed).toMatchObject({ reason: "lost", applied: "unknown" })
  expect(asked(1)).toEqual([])
})

it("fails when the client closes or does not reconnect", async () => {
  const closing = fixture()
  const closed = failed(closing.rename())
  closing.session.close()
  expect(await closed).toBeInstanceOf(CallFailed)
  expect(await failed(closing.rename())).toMatchObject({ reason: "not_connected" })
  const alone = fixture({ reconnect: false })
  const dropped = failed(alone.rename())
  alone.wires[0].drop()
  expect(await dropped).toMatchObject({ reason: "lost", applied: "unknown" })
  expect(alone.clock.waiting).toBe(0)
})

it("fails a new call at once while reconnecting", async () => {
  const { wires, rename } = fixture()
  wires[0].drop()
  expect(await failed(rename())).toMatchObject({ reason: "not_connected", applied: "no" })
})

it("reads whether a refused call happened from the gateway's answer", async () => {
  const { wires, rename, asked } = fixture()
  for (const [said, told] of [
    ["no", "no"],
    ["unknown", "unknown"],
    [undefined, "unknown"],
    ["maybe", "unknown"],
  ] as const) {
    const renamed = failed(rename())
    const { id } = asked(0).at(-1)!
    const error = { code: "name_taken", message: "taken", applied: said }
    wires[0].say(JSON.stringify({ type: "res", id, ok: false, error }))
    expect(await renamed).toMatchObject({ code: "name_taken", applied: told, runId: id })
  }
})

connectionContract("The managed connection", () => {
  const { session, wires, reconnected } = fixture()
  let said = 1
  return {
    connection: session,
    down: async () => wires.at(-1)!.drop(),
    up: reconnected,
    close: () => session.close(),
    answer: (id, payload) =>
      wires.at(-1)!.say(JSON.stringify({ type: "res", id, ok: true, payload })),
    say: (event, payload) =>
      wires
        .at(-1)!
        .say(
          JSON.stringify({ type: "event", event, payload, seq: ++said, stateVersion: 0 }),
        ),
  }
})

connectionContract("The pretend connection", () => {
  const connection = new FakeConnection()
  return {
    connection,
    down: async () => connection.drop(),
    up: async () => connection.become(home),
    close: () => connection.become("closed"),
    answer: (runId, payload) =>
      connection.answer(
        payload,
        connection.sends.findIndex((send) => send.runId === runId) + 1,
      ),
    say: (event, payload) => connection.say(event, payload),
  }
})
