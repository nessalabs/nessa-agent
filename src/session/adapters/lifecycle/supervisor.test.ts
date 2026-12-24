import { afterEach, describe, expect, it, vi } from "vitest"
import {
  CallFailed,
  NessaConnectionClosedError,
  type NessaClient,
} from "@nessa/client/internal"
import { createSessionHandle } from "../client/handle"
import {
  connectDevSession,
  SessionHealthError,
  type EstablishedDevSession,
} from "../client/dev-session"
import { superviseSession } from "./supervisor"

type Client = EstablishedDevSession["client"]
type State = Client["connectionState"]
const interrupted = () => new NessaConnectionClosedError(1006, "transport interrupted")
function connection(initial?: Error) {
  let state: State = initial
    ? { status: "closed", error: initial }
    : { status: "connected" }
  const closers = new Set<(error: Error) => void>()
  const observers = new Set<(state: State) => void>()
  const close = vi.fn()
  const client = {
    get connectionState() {
      return state
    },
    productSession: { gatewayId: "gateway" },
    close,
    onClose(callback: (error: Error) => void) {
      if (initial) callback(initial)
      closers.add(callback)
      return () => {
        closers.delete(callback)
      }
    },
    onConnectionStateChange(callback: (state: State) => void) {
      observers.add(callback)
      return () => {
        observers.delete(callback)
      }
    },
  } as unknown as Client
  return {
    established: {
      client,
      hello: client.productSession,
      health: { ok: true, runtimeStatus: "ready", uptimeMs: 1 },
    } as EstablishedDevSession,
    close,
    closeCallbacks: () => [...closers],
    stateCallbacks: () => [...observers],
    disconnect(error: Error) {
      state = { status: "closed", error }
      for (const callback of [...closers]) callback(error)
    },
    state(next: State) {
      state = next
      for (const callback of observers) callback(next)
    },
  }
}
function setup(connect: () => Promise<EstablishedDevSession>) {
  const session = createSessionHandle()
  const connecting = vi.fn(),
    reconnecting = vi.fn(),
    ready = vi.fn(),
    failed = vi.fn()
  const dispose = superviseSession({
    session,
    connect,
    connecting,
    reconnecting,
    ready,
    failed,
  })
  return { session, connecting, reconnecting, ready, failed, dispose }
}

afterEach(() => vi.useRealTimers())
describe("application session supervision", () => {
  it("retries exhausted startup transport attempts until the gateway returns", async () => {
    vi.useFakeTimers()
    const active = connection()
    const connect = vi
      .fn()
      .mockRejectedValueOnce(interrupted())
      .mockRejectedValueOnce(interrupted())
      .mockResolvedValue(active.established)
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(1_500)
    expect(connect).toHaveBeenCalledTimes(3)
    expect(owner.session.get()).toBe(active.established.client)
    expect(owner.failed).not.toHaveBeenCalled()
    owner.dispose()
  })
  it("starts a fresh client after exhausted live retries and ignores stale callbacks", async () => {
    vi.useFakeTimers()
    const first = connection(),
      second = connection()
    const connect = vi
      .fn()
      .mockResolvedValueOnce(first.established)
      .mockResolvedValue(second.established)
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(0)
    const stale = first.closeCallbacks()[0]
    first.disconnect(interrupted())
    expect(owner.session.get()).toBeNull()
    await vi.advanceTimersByTimeAsync(500)
    stale(interrupted())
    await vi.advanceTimersByTimeAsync(10_000)
    expect(connect).toHaveBeenCalledTimes(2)
    expect(owner.session.get()).toBe(second.established.client)
    owner.dispose()
  })
  it("lets the current client reconnect without starting a competing connection", async () => {
    vi.useFakeTimers()
    const active = connection(),
      connect = vi.fn().mockResolvedValue(active.established)
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(0)
    active.state({ status: "reconnecting", attempt: 1 } as State)
    expect(owner.session.get()).toBeNull()
    expect(owner.reconnecting).toHaveBeenCalledOnce()
    expect(owner.connecting).toHaveBeenCalledOnce()
    expect(owner.ready).toHaveBeenCalledOnce()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(connect).toHaveBeenCalledTimes(1)
    active.state({ status: "connected" })
    expect(owner.session.get()).toBe(active.established.client)
    expect(owner.reconnecting).toHaveBeenCalledOnce()
    expect(owner.ready).toHaveBeenCalledTimes(2)
    owner.dispose()
  })
  it("does not automatically retry terminal authentication errors", async () => {
    vi.useFakeTimers()
    const connect = vi.fn().mockRejectedValue(new Error("Credential unavailable"))
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(60_000)
    expect(connect).toHaveBeenCalledTimes(1)
    expect(owner.failed).toHaveBeenCalledWith("Credential unavailable")
    owner.dispose()
    // An explicit Retry remounts the lifetime, with fresh credential discovery.
    const next = connection(),
      retry = setup(vi.fn().mockResolvedValue(next.established))
    await vi.advanceTimersByTimeAsync(0)
    expect(retry.session.get()).toBe(next.established.client)
    retry.dispose()
  })
  it("cancels pending retry timers when the application unmounts", async () => {
    vi.useFakeTimers()
    const connect = vi.fn().mockRejectedValue(interrupted()),
      owner = setup(connect)
    await vi.advanceTimersByTimeAsync(0)
    owner.dispose()
    await vi.advanceTimersByTimeAsync(60_000)
    expect(connect).toHaveBeenCalledTimes(1)
  })
  it("closes a late connection after owner disposal without publishing readiness", async () => {
    let resolve!: (value: EstablishedDevSession) => void
    const owner = setup(
      () =>
        new Promise((done) => {
          resolve = done
        }),
    )
    owner.dispose()
    const late = connection()
    resolve(late.established)
    await Promise.resolve()
    expect(late.close).toHaveBeenCalledOnce()
    expect(owner.ready).not.toHaveBeenCalled()
    expect(owner.session.get()).toBeNull()
  })
  it("recovers an already-closed returned client without publishing stale readiness", async () => {
    vi.useFakeTimers()
    const closed = connection(interrupted()),
      active = connection()
    const owner = setup(
      vi
        .fn()
        .mockResolvedValueOnce(closed.established)
        .mockResolvedValue(active.established),
    )
    await vi.advanceTimersByTimeAsync(0)
    expect(owner.ready).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(500)
    expect(owner.session.get()).toBe(active.established.client)
    owner.dispose()
  })
  it("uses the typed health-check cause to recover a transport interruption", async () => {
    vi.useFakeTimers()
    const connect = vi
      .fn()
      .mockRejectedValueOnce(new SessionHealthError("health interrupted", interrupted()))
      .mockResolvedValue(connection().established)
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(500)
    expect(owner.ready).toHaveBeenCalledOnce()
    owner.dispose()
  })
})

it("says why the opening check failed for good, not which call failed", async () => {
  const invalid = new NessaConnectionClosedError(4005, "")
  const close = vi.fn()
  const getGatewayHealth = () =>
    Promise.reject(new CallFailed("server.health", "lost", "no", { cause: invalid }))
  const connect = vi.fn(async () => ({
    calls: { connection: { getGatewayHealth } },
    close,
  }))
  const owner = setup(() =>
    connectDevSession({ connect: connect as unknown as typeof NessaClient.connect }),
  )
  await vi.waitFor(() => expect(owner.failed).toHaveBeenCalledWith(invalid.message))
  expect(connect).toHaveBeenCalledOnce()
  expect(close).toHaveBeenCalledOnce()
  owner.dispose()
})

it("reports terminal failures to the owning browser lifecycle after detaching the client", async () => {
  vi.useFakeTimers()
  const active = connection()
  const session = createSessionHandle()
  const onTerminalFailure = vi.fn(() => expect(session.get()).toBeNull())
  const dispose = superviseSession({
    session,
    connect: async () => active.established,
    connecting: vi.fn(),
    reconnecting: vi.fn(),
    ready: vi.fn(),
    failed: vi.fn(),
    onTerminalFailure,
  })
  await vi.advanceTimersByTimeAsync(0)
  const expired = new NessaConnectionClosedError(4003, "")
  active.disconnect(expired)
  expect(onTerminalFailure).toHaveBeenCalledWith(expired)
  dispose()
})

describe("session supervision ordering regressions", () => {
  it("caps consecutive transport retries at five seconds and cancels the last timer", async () => {
    vi.useFakeTimers()
    const connect = vi.fn().mockRejectedValue(interrupted())
    const owner = setup(connect)
    const delays = [500, 1_000, 2_000, 4_000, 5_000, 5_000]
    await vi.advanceTimersByTimeAsync(0)
    for (const expected of delays) {
      const before = connect.mock.calls.length
      await vi.advanceTimersByTimeAsync(expected - 1)
      expect(connect).toHaveBeenCalledTimes(before)
      await vi.advanceTimersByTimeAsync(1)
      expect(connect).toHaveBeenCalledTimes(before + 1)
    }
    expect(owner.session.get()).toBeNull()
    expect(owner.failed).not.toHaveBeenCalled()
    owner.dispose()
    expect(vi.getTimerCount()).toBe(0)
  })

  it.each([0, 300, 12_000])(
    "honors retryAfterMs %i without shortening local backoff",
    async (retryAfterMs) => {
      vi.useFakeTimers()
      const active = connection()
      const connect = vi
        .fn()
        .mockRejectedValueOnce(
          new NessaConnectionClosedError(
            1013,
            JSON.stringify({
              code: "gateway_overloaded",
              retryable: true,
              retryAfterMs,
            }),
          ),
        )
        .mockResolvedValue(active.established)
      const owner = setup(connect)
      const delay = Math.max(500, retryAfterMs)
      await vi.advanceTimersByTimeAsync(delay - 1)
      expect(connect).toHaveBeenCalledOnce()
      await vi.advanceTimersByTimeAsync(1)
      expect(connect).toHaveBeenCalledTimes(2)
      expect(owner.session.get()).toBe(active.established.client)
      owner.dispose()
    },
  )

  it("resets the backoff after recovery and releases retired subscriptions", async () => {
    vi.useFakeTimers()
    const first = connection(),
      second = connection()
    const connect = vi
      .fn()
      .mockRejectedValueOnce(interrupted())
      .mockRejectedValueOnce(interrupted())
      .mockResolvedValueOnce(first.established)
      .mockResolvedValue(second.established)
    const owner = setup(connect)
    await vi.advanceTimersByTimeAsync(1_500)
    first.disconnect(interrupted())
    expect(first.closeCallbacks()).toHaveLength(0)
    expect(first.close).toHaveBeenCalledOnce()
    await vi.advanceTimersByTimeAsync(499)
    expect(connect).toHaveBeenCalledTimes(3)
    await vi.advanceTimersByTimeAsync(1)
    expect(connect).toHaveBeenCalledTimes(4)
    expect(owner.session.get()).toBe(second.established.client)
    owner.dispose()
    expect(second.closeCallbacks()).toHaveLength(0)
    expect(second.close).toHaveBeenCalledOnce()
    expect(vi.getTimerCount()).toBe(0)
  })

  it("ignores a rejected connection after disposal without scheduling recovery", async () => {
    vi.useFakeTimers()
    let reject!: (error: Error) => void
    const connect = vi.fn(
      () =>
        new Promise<EstablishedDevSession>((_resolve, fail) => {
          reject = fail
        }),
    )
    const owner = setup(connect)
    owner.dispose()
    reject(interrupted())
    await vi.advanceTimersByTimeAsync(60_000)
    expect(connect).toHaveBeenCalledOnce()
    expect(owner.failed).not.toHaveBeenCalled()
    expect(owner.ready).not.toHaveBeenCalled()
    expect(owner.session.get()).toBeNull()
    expect(vi.getTimerCount()).toBe(0)
  })

  it("ignores captured state and close callbacks after disposal", async () => {
    vi.useFakeTimers()
    const active = connection()
    const owner = setup(async () => active.established)
    await vi.advanceTimersByTimeAsync(0)
    const staleClose = active.closeCallbacks()[0]!
    const staleStates = active.stateCallbacks()
    owner.dispose()
    const readyCount = owner.ready.mock.calls.length
    const reconnectCount = owner.reconnecting.mock.calls.length
    staleClose(interrupted())
    for (const callback of staleStates) {
      callback({ status: "reconnecting", attempt: 1 } as State)
      callback({ status: "connected" })
    }
    await vi.advanceTimersByTimeAsync(60_000)
    expect(owner.ready).toHaveBeenCalledTimes(readyCount)
    expect(owner.reconnecting).toHaveBeenCalledTimes(reconnectCount)
    expect(owner.session.get()).toBeNull()
    expect(active.stateCallbacks()).toHaveLength(0)
    expect(vi.getTimerCount()).toBe(0)
  })
})
