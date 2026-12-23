import { describe, expect, it, vi } from "vitest"
import { NessaConnectionClosedError } from "@nessa/client"
import { Dashboard, type DashboardClient } from "./dashboard.js"
import { link, standalone, type Link, type LinkEvent } from "./link.js"

const revoked = () => new NessaConnectionClosedError(4002, "credential_revoked")

function client(
  health: () => Promise<{ ok: boolean }> = async () => ({ ok: true }),
  closedWith?: Error,
) {
  let listener: (error: Error) => void = () => {}
  const fake = {
    connection: { getGatewayHealth: vi.fn(health) },
    sessions: { list: vi.fn(async () => ({ conversations: [{}, {}] })) },
    close: vi.fn(),
    onClose: (next: (error: Error) => void) => {
      listener = next
      if (closedWith) next(closedWith)
      return () => {}
    },
  } as unknown as DashboardClient
  return { fake, closeSocket: (error: Error) => listener(error) }
}

describe("the link", () => {
  it("holds its rules on every state reached in up to eight events", () => {
    const events = (state: Link): LinkEvent[] => [
      { type: "connect" },
      { type: "disconnect" },
      { type: "revoked" },
      ...[state.version - 1, state.version].flatMap((version) => [
        { type: "opened" as const, version },
        { type: "failed" as const, version, revoked: true },
        { type: "failed" as const, version, revoked: false },
      ]),
    ]
    const seen = new Set<string>()
    let frontier: Link[] = [standalone]
    for (let depth = 0; depth < 8; depth += 1) {
      const next: Link[] = []
      for (const state of frontier)
        for (const event of events(state)) {
          const after = link(state, event)
          if (state.phase === "stopped") expect(after.link).toBe(state)
          if (after.link.phase === "connected" && state.phase !== "connected") {
            expect(event).toEqual({ type: "opened", version: state.version })
            expect(state.phase).toBe("connecting")
          }
          if (
            event.type === "opened" &&
            !(state.phase === "connecting" && state.version === event.version)
          )
            expect(after.close).toBe(true)
          expect(after.link.version).toBeGreaterThanOrEqual(state.version)
          expect(after.open).toBe(
            after.link.phase === "connecting" && after.link.version > state.version,
          )
          const key = JSON.stringify(after.link)
          if (!seen.has(key)) {
            seen.add(key)
            next.push(after.link)
          }
        }
      frontier = next
    }
    expect(seen.size).toBeGreaterThan(10)
  })
})

describe("the dashboard", () => {
  it("works with no key, and shows Nessa's answer with one", async () => {
    const { fake } = client()
    const dashboard = new Dashboard(
      async () => fake,
      () => 3,
    )
    expect(await dashboard.summary()).toEqual({ link: "standalone", tasks: 3 })
    await dashboard.connect("key")
    expect(await dashboard.summary()).toEqual({
      link: "connected",
      tasks: 3,
      nessa: { healthy: true, chats: 2 },
    })
  })

  it("closes a client its link no longer wants, unread", async () => {
    const { fake } = client()
    let opened!: (value: DashboardClient) => void
    const dashboard = new Dashboard(
      () => new Promise((resolve) => (opened = resolve)),
      () => 0,
    )
    const connecting = dashboard.connect("key")
    dashboard.disconnect()
    opened(fake)
    await connecting
    expect(fake.close).toHaveBeenCalled()
    expect(fake.connection.getGatewayHealth).not.toHaveBeenCalled()
    expect(dashboard.link.phase).toBe("standalone")
  })

  it("stops for good once its key is revoked", async () => {
    const { fake, closeSocket } = client()
    const open = vi.fn(async () => fake)
    const dashboard = new Dashboard(open, () => 1)
    await dashboard.connect("key")
    closeSocket(revoked())
    expect(await dashboard.summary()).toEqual({
      link: "stopped",
      tasks: 1,
      why: "the key was revoked",
    })
    await dashboard.connect("key")
    expect(open).toHaveBeenCalledTimes(1)
  })

  it("stops when a read is refused for a revoked key", async () => {
    const { fake } = client(async () => {
      throw revoked()
    })
    const dashboard = new Dashboard(
      async () => fake,
      () => 1,
    )
    await dashboard.connect("key")
    expect((await dashboard.summary()).link).toBe("stopped")
    expect(fake.close).toHaveBeenCalled()
  })

  it("stops when the key was revoked before it connected", async () => {
    const dashboard = new Dashboard(
      async () => {
        throw revoked()
      },
      () => 1,
    )
    await dashboard.connect("key")
    expect(dashboard.link.phase).toBe("stopped")
  })
})

describe("overlapping connects", () => {
  it("open one connection, and a late failure of a second call cannot drop the first", async () => {
    const healthy = client()
    let opens = 0
    let resolveFirst!: (value: DashboardClient) => void
    const dashboard = new Dashboard(
      () => {
        opens += 1
        return opens === 1
          ? new Promise<DashboardClient>((resolve) => {
              resolveFirst = resolve
            })
          : Promise.reject(new Error("refused"))
      },
      () => 3,
    )
    const first = dashboard.connect("key")
    await dashboard.connect("key")
    resolveFirst(healthy.fake)
    await first
    expect(opens).toBe(1)
    expect(dashboard.link.phase).toBe("connected")
    expect(healthy.fake.close).not.toHaveBeenCalled()
  })
})

describe("a client closed before the dashboard listened", () => {
  it("stops on a revoke it was told late, and releases the client", async () => {
    const closed = client(undefined, revoked())
    const dashboard = new Dashboard(
      async () => closed.fake,
      () => 3,
    )
    await dashboard.connect("key")
    expect(dashboard.link.phase).toBe("stopped")
    expect(closed.fake.close).toHaveBeenCalled()
  })

  it("goes back to standalone when it closed for another reason", async () => {
    const closed = client(undefined, new Error("retries exhausted"))
    const dashboard = new Dashboard(
      async () => closed.fake,
      () => 3,
    )
    await dashboard.connect("key")
    expect(dashboard.link.phase).toBe("standalone")
    expect(closed.fake.close).toHaveBeenCalled()
  })
})
