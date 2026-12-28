import { describe, expect, it, vi } from "vitest"
import type { NessaCloudStatus } from "@nessa/client/internal"
import type { HandoverStage } from "../../model/handover"
import { signedOut } from "../../model/handover"
import {
  ASKS_POLL_MS,
  HANDED_POLL_MS,
  handovers,
  MORE_ASKS,
  RESTING_POLL_MS,
  SETTLING_POLL_MS,
  UNREAD_ASKS,
} from "./handovers"

const handed = (stage: HandoverStage) => ({
  sessionId: "c1",
  side: "given" as const,
  stage,
  username: "alex",
  trouble: null,
  told: null,
  invitationId: "i0",
})
const ask = {
  invitationId: "i1",
  username: "maya",
  title: null,
  bytes: 10,
  askedAtMs: 1,
}

function setUp({ state = "connected" }: { state?: string } = {}) {
  const world = {
    state,
    isVisible: true,
    items: [] as ReturnType<typeof handed>[],
    asks: [ask],
    isWhole: true,
    areChatsWhole: true,
    account: "ana",
    isReachable: true,
    stays: null as string | null,
  }
  const listHandoverAsks = vi.fn(async () => ({
    items: world.asks,
    complete: world.isWhole,
    trouble: null as string | null,
  }))
  const listHandovers = vi.fn(async () => ({
    items: world.items,
    complete: world.areChatsWhole,
  }))
  const ended = vi.fn(async () => ({
    handover: world.items[0] ?? null,
    stays: world.stays,
  }))
  const status = () =>
    ({
      state: world.state,
      account: { account: world.account },
    }) as unknown as NessaCloudStatus
  const attention = new Set<() => void>()
  const changes = new Set<() => void>()
  const timers: { ms: number; run: () => void; off: boolean }[] = []
  const machines = {
    listHandovers,
    listHandoverAsks,
    startHandover: ended,
    acceptHandover: ended,
    endHandover: ended,
    declineHandover: vi.fn(async () => ({ stays: world.stays })),
  }
  const held = handovers({
    connected: async () =>
      ({
        machines,
        cloud: {
          getStatus: async () => {
            if (!world.isReachable) throw new Error("gone")
            return status()
          },
        },
      }) as unknown as Awaited<ReturnType<Parameters<typeof handovers>[0]["connected"]>>,
    onAttention: (run) => {
      attention.add(run)
      return () => attention.delete(run)
    },
    onChanged: (run) => {
      changes.add(run)
      return () => changes.delete(run)
    },
    isVisible: () => world.isVisible,
    after: (ms, run) => {
      const timer = {
        ms,
        off: false,
        run: () => {
          timer.off = true
          run()
        },
      }
      timers.push(timer)
      return () => {
        timer.off = true
      }
    },
  })
  const waiting = () => timers.filter((timer) => !timer.off)
  return { world, held, machines, listHandoverAsks, waiting, attention, changes, status }
}

describe("what is handed over", () => {
  it("spec_handover_021: is read again as soon as the gateway says that it changed", async () => {
    const { world, held, changes } = setUp()
    const heard = vi.fn()
    const stop = held.subscribe(heard)
    const unfollow = held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalled())
    world.items = [handed("theirs")]
    world.asks = []
    for (const changed of changes) changed()
    await vi.waitFor(() => expect(held.current()[0]?.stage).toBe("theirs"))
    await vi.waitFor(() =>
      expect(heard).toHaveBeenLastCalledWith(
        expect.objectContaining({ isSignedIn: true, items: [] }),
      ),
    )
    stop()
    unfollow()
    expect(changes.size).toBe(0)
  })

  it("is asked often while a chat travels, less while someone else has it, seldom otherwise", async () => {
    const { world, held, waiting } = setUp()
    const stop = held.subscribe(() => {})
    for (const [stage, ms] of [
      ["returning", SETTLING_POLL_MS],
      ["theirs", HANDED_POLL_MS],
      ["over", RESTING_POLL_MS],
    ] as const) {
      world.items = [handed(stage)]
      await held.read()
      await vi.waitFor(() => expect(waiting().map((timer) => timer.ms)).toEqual([ms]))
    }
    stop()
    expect(waiting()).toEqual([])
  })

  it("a chat that is no longer named is over, also when not every chat was named", async () => {
    const { world, held } = setUp()
    world.areChatsWhole = false
    world.items = [handed("theirs")]
    await held.read()
    world.items = []
    await held.read()
    expect(held.current()).toEqual([])
  })

  it("[HANDOVER-019|test|a-refusal-is-handed-to-who-asked] an order that did nothing gives its reason, and what it did is heard at once", async () => {
    const { world, held } = setUp()
    const heard = vi.fn()
    held.subscribe(heard)
    world.stays = "nobody on Nessa is called cyd"
    expect(await held.start("c1", "cyd")).toBe("nobody on Nessa is called cyd")
    world.stays = null
    world.items = [handed("asked")]
    expect(await held.start("c1", "alex")).toBe(null)
    expect(heard).toHaveBeenLastCalledWith([
      expect.objectContaining({ sessionId: "c1", stage: "asked" }),
    ])
  })
})

describe("invitations", () => {
  it("[HANDOVER-018|test|asked-for-once-a-minute-while-seen] they are asked for when the window follows, once a minute while it is seen, and when the page opens", async () => {
    const { world, held, waiting, attention, listHandoverAsks } = setUp()
    const heard = vi.fn()
    const stop = held.asks.follow(heard)
    await vi.waitFor(() =>
      expect(heard).toHaveBeenLastCalledWith({
        isSignedIn: true,
        items: [ask],
        trouble: null,
      }),
    )
    expect(waiting().map((timer) => timer.ms)).toEqual([ASKS_POLL_MS])
    for (const run of attention) run()
    expect(listHandoverAsks).toHaveBeenCalledTimes(1)

    world.isVisible = false
    waiting()[0]!.run()
    expect(listHandoverAsks).toHaveBeenCalledTimes(1)
    world.isVisible = true
    for (const run of attention) run()
    await vi.waitFor(() => expect(listHandoverAsks).toHaveBeenCalledTimes(2))

    await held.asks.look()
    expect(listHandoverAsks).toHaveBeenCalledTimes(3)
    expect(heard).toHaveBeenCalledTimes(1)
    stop()
    expect(waiting()).toEqual([])
    expect(attention.size).toBe(0)

    held.asks.follow(heard)
    await vi.waitFor(() => expect(listHandoverAsks).toHaveBeenCalledTimes(4))
    await vi.waitFor(() => expect(waiting()).toHaveLength(1))
  })

  it("[HANDOVER-018|test|signed-out-asks-for-nothing] while signed out of Nessa Cloud nobody is asked and nothing is said", async () => {
    const { world, held, waiting, attention, listHandoverAsks } = setUp({
      state: "disconnected",
    })
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(waiting()).toHaveLength(1))
    expect(listHandoverAsks).not.toHaveBeenCalled()
    expect(heard).not.toHaveBeenCalled()
    world.state = "connected"
    for (const run of attention) run()
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
  })

  it("[HANDOVER-018|test|another-account-shows-its-own] signing out or in as someone else drops the old invitations at once and asks again", async () => {
    const { world, held, listHandoverAsks, status } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    held.asks.signedInAs(status())
    expect(listHandoverAsks).toHaveBeenCalledTimes(1)
    world.account = "ben"
    world.asks = [{ ...ask, invitationId: "i2" }]
    held.asks.signedInAs(status())
    expect(heard).toHaveBeenLastCalledWith(signedOut)
    await vi.waitFor(() =>
      expect(heard).toHaveBeenLastCalledWith({
        isSignedIn: true,
        items: world.asks,
        trouble: null,
      }),
    )
    world.state = "disconnected"
    held.asks.signedInAs(status())
    expect(heard).toHaveBeenLastCalledWith(signedOut)
  })

  it("an account changed elsewhere drops the old invitations before the new ones are read", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    const { world, held, listHandoverAsks } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    world.account = "ben"
    listHandoverAsks.mockRejectedValueOnce(new Error("gone"))
    await held.asks.look()
    expect(heard).toHaveBeenLastCalledWith({ ...signedOut, trouble: UNREAD_ASKS })
    warn.mockRestore()
  })

  it("a failed look is forgotten once it is known that nobody is signed in", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    const { world, held, listHandoverAsks } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    world.state = "disconnected"
    await held.asks.look()
    world.isReachable = false
    await held.asks.look()
    expect(heard).toHaveBeenLastCalledWith({ ...signedOut, trouble: UNREAD_ASKS })
    world.isReachable = true
    await held.asks.look()
    expect(heard).toHaveBeenLastCalledWith(signedOut)
    expect(listHandoverAsks).toHaveBeenCalledTimes(1)
    warn.mockRestore()
  })

  it("Nessa Cloud out of reach keeps the invitations that were read", async () => {
    const { held, listHandoverAsks } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    const trouble = "Nessa Cloud can’t be reached"
    listHandoverAsks.mockResolvedValueOnce({ items: [], complete: true, trouble })
    await held.asks.look()
    expect(heard).toHaveBeenLastCalledWith({ isSignedIn: true, items: [ask], trouble })
  })

  it("a list that can’t be read keeps what was read and says so", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
    const { held, listHandoverAsks } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    listHandoverAsks.mockRejectedValueOnce(new Error("gone"))
    await held.asks.look()
    expect(heard).toHaveBeenLastCalledWith({
      isSignedIn: true,
      items: [ask],
      trouble: UNREAD_ASKS,
    })
    expect(warn).toHaveBeenCalled()
    warn.mockRestore()
  })

  it("a list that doesn't hold all of them says so", async () => {
    const { world, held } = setUp()
    world.isWhole = false
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() =>
      expect(heard).toHaveBeenLastCalledWith({
        isSignedIn: true,
        items: [ask],
        trouble: MORE_ASKS,
      }),
    )
  })

  it("an answered invitation is gone from the list without waiting for the minute", async () => {
    const { world, held } = setUp()
    const heard = vi.fn()
    held.asks.follow(heard)
    await vi.waitFor(() => expect(heard).toHaveBeenCalledTimes(1))
    world.asks = []
    expect(await held.decline("i1")).toBe(null)
    expect(heard).toHaveBeenLastCalledWith({ isSignedIn: true, items: [], trouble: null })
  })
})
