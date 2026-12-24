import { describe, expect, it, vi } from "vitest"
import type { Part, Taken } from "../domain/model/follow"
import {
  FakeFollowGateway,
  FakeFollowTiming,
  type FakeRefusal,
} from "../ports/follow-link-fake"
import { following, type FollowOptions } from "./following"

const turn = () => new Promise<void>((resolve) => setImmediate(resolve))
const start = (change: number): Part<number> => ({
  change,
  place: String(change),
  whole: true,
})
const placed = (change: number): Part<number> => ({ change, place: String(change) })

function follow(options: FollowOptions = {}, connected = true, chance = () => 1) {
  const gateway = new FakeFollowGateway(connected)
  const timing = new FakeFollowTiming(chance)
  const states: string[] = []
  const loop = following<number, FakeRefusal>(gateway, timing, {
    onState: (state, code) => states.push(code ? `${state}: ${code}` : state),
    ...options,
  })
  const listening = vi.spyOn(
    options.signal ?? new AbortController().signal,
    "addEventListener",
  )
  const deaf = vi.spyOn(
    options.signal ?? new AbortController().signal,
    "removeEventListener",
  )
  const nothingLeft = () => {
    expect(deaf.mock.calls.length).toBeGreaterThanOrEqual(listening.mock.calls.length)
    expect(gateway.served.size).toBe(0)
    expect(gateway.strayStops).toEqual([])
    expect(gateway.listeners).toBe(0)
    expect(timing.waits()).toEqual([])
  }
  return { gateway, timing, states, loop, nothingLeft }
}

const settled = async <T>(promise: Promise<T>): Promise<T | "waits"> =>
  Promise.race([promise, turn().then(() => "waits" as const)])

const value = async (next: Promise<IteratorResult<Taken<number>>>) => (await next).value

describe("leaving a follow", () => {
  const ways = {
    break: async (setup: ReturnType<typeof follow>) => {
      setup.gateway.connect(true)
      const reads = (async () => {
        for await (const taken of setup.loop) {
          expect(taken).toEqual({ start: true, changes: [1], more: false, place: "1" })
          break
        }
      })()
      setup.gateway.tell(start(1))
      await reads
    },
    return: async ({ loop }: ReturnType<typeof follow>) => {
      const waiting = loop.next()
      expect(await loop.return()).toEqual({ done: true, value: undefined })
      expect(await waiting).toEqual({ done: true, value: undefined })
      await loop.return()
    },
    throw: async ({ loop }: ReturnType<typeof follow>) => {
      const waiting = loop.next()
      await expect(loop.throw(new Error("mine"))).rejects.toThrow("mine")
      expect(await waiting).toEqual({ done: true, value: undefined })
    },
  }

  it.each(Object.entries(ways))(
    "[FOLLOW-008|test|leaving-once] stops once by %s",
    async (_, leave) => {
      const setup = follow()
      await leave(setup)
      setup.nothingLeft()
      expect(setup.gateway.opened).toHaveLength(1)
      expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
      expect(setup.gateway.opened).toHaveLength(1)
    },
  )

  it("[FOLLOW-008|test|leaving-during-a-pause] leaves no timer behind", async () => {
    const { gateway, loop, nothingLeft } = follow()
    void loop.next()
    gateway.end({ again: true })
    await loop.return()
    nothingLeft()
  })

  it("[FOLLOW-008|test|never-read] asks for nothing until the caller reads", async () => {
    const setup = follow()
    setup.nothingLeft()
    await setup.loop.return()
    expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
    expect(setup.gateway.opened).toEqual([])
    setup.nothingLeft()
  })

  it("[FOLLOW-008|test|leaving-from-on-state] leaves nothing when the caller leaves while it is told a state", async () => {
    for (const at of ["opening", "live"]) {
      const caller = new AbortController()
      const setup = follow({
        signal: caller.signal,
        onState: (state) => {
          if (state === at) caller.abort()
        },
      })
      const first = setup.loop.next()
      setup.gateway.tell(start(1))
      await first
      expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
      setup.nothingLeft()
    }
  })
})

describe("an abort", () => {
  const aborting = () => {
    const caller = new AbortController()
    return { caller, ...follow({ signal: caller.signal }) }
  }

  it("[FOLLOW-009|test|abort-before-reading] opens nothing when it came first", async () => {
    const { caller, gateway, loop, nothingLeft } = aborting()
    caller.abort()
    expect(await loop.next()).toEqual({ done: true, value: undefined })
    expect(gateway.opened).toEqual([])
    nothingLeft()
  })

  it("[FOLLOW-009|test|abort-in-first-start] ends a first start quietly", async () => {
    const { caller, gateway, loop, nothingLeft, states } = aborting()
    const first = loop.next()
    gateway.tell({ ...start(2), more: true })
    expect(await value(first)).toEqual({
      start: true,
      changes: [2],
      more: true,
      place: "2",
    })
    const rest = loop.next()
    caller.abort()
    expect(await rest).toEqual({ done: true, value: undefined })
    expect(states).toEqual(["opening"])
    nothingLeft()
  })

  it("[FOLLOW-009|test|abort-in-later-start] keeps an unfinished later start from the caller", async () => {
    const { caller, gateway, loop, nothingLeft } = aborting()
    const first = loop.next()
    gateway.tell(start(1))
    await first
    const later = loop.next()
    gateway.tell({ ...start(5), more: true })
    expect(await settled(later)).toBe("waits")
    caller.abort()
    expect(await later).toEqual({ done: true, value: undefined })
    nothingLeft()
  })

  it("[FOLLOW-009|test|abort-with-changes-waiting] gives nothing that waited", async () => {
    const { caller, gateway, loop, nothingLeft } = aborting()
    const first = loop.next()
    gateway.tell(start(1))
    await first
    gateway.tell(placed(2))
    caller.abort()
    expect(await loop.next()).toEqual({ done: true, value: undefined })
    nothingLeft()
  })
})

describe("the state it tells", () => {
  it("[FOLLOW-010|test|live-after-showing] says live once the caller comes back from a complete start", async () => {
    const { gateway, loop, states } = follow()
    const first = loop.next()
    expect(states).toEqual(["opening"])
    gateway.tell({ ...start(2), more: true })
    await first
    const second = loop.next()
    gateway.tell(placed(1))
    await second
    expect(states).toEqual(["opening"])
    void loop.next()
    expect(states).toEqual(["opening", "live"])
  })

  it("[FOLLOW-010|test|waiting-told-at-once] tells a lost connection while the caller is busy", async () => {
    const { gateway, loop, states } = follow()
    const first = loop.next()
    gateway.tell(start(1))
    await first
    gateway.connect(false)
    expect(states).toEqual(["opening", "waiting"])
    gateway.connect(true)
    expect(gateway.opened).toEqual([
      { open: 1, after: undefined },
      { open: 2, after: "1" },
    ])
    gateway.tell({ place: "1" })
    void loop.next()
    expect(states).toEqual(["opening", "waiting", "catching up", "live"])
  })

  it("[FOLLOW-010|test|reasons-change] tells a new reason for the same state", () => {
    const { gateway, loop, states } = follow()
    void loop.next()
    gateway.end({ again: true, code: "busy" })
    gateway.connect(false)
    expect(states).toEqual(["opening", "waiting: busy", "waiting"])
  })

  it("[FOLLOW-010|test|lost-while-waiting] tells a connection lost during a pause", () => {
    const { gateway, loop, states } = follow()
    void loop.next()
    gateway.end({ again: true })
    gateway.connect(false)
    expect(states).toEqual(["opening", "waiting", "waiting"])
    gateway.connect(false)
    expect(states).toHaveLength(3)
  })

  it("[FOLLOW-010|test|read-ahead] counts a second read as coming back", () => {
    const { gateway, loop, states } = follow()
    void loop.next()
    void loop.next()
    gateway.tell(start(1))
    expect(states).toEqual(["opening", "live"])
  })

  it("[FOLLOW-010|test|on-state-throws] throws what onState threw, and leaves", async () => {
    const setup = follow({
      onState: () => {
        throw new Error("no such row")
      },
    })
    await expect(setup.loop.next()).rejects.toThrow("no such row")
    expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
    setup.nothingLeft()
  })
})

describe("coming back", () => {
  it("[FOLLOW-011|test|again-after-a-pause] waits, says why, and opens again", async () => {
    const { gateway, loop, states, timing } = follow()
    void loop.next()
    gateway.end({ again: true, code: "busy" })
    expect(states).toEqual(["opening", "waiting: busy"])
    expect(timing.waits()).toEqual([250])
    timing.pass(249)
    expect(gateway.opened).toHaveLength(1)
    timing.pass(1)
    expect(gateway.opened).toHaveLength(2)
    gateway.end({ again: true })
    expect(timing.waits()).toEqual([500])
  })

  it("[FOLLOW-011|test|not-all-together] takes chance into the pause", () => {
    const { gateway, loop, timing } = follow({}, true, () => 0)
    void loop.next()
    gateway.end({ again: true })
    expect(timing.waits()).toEqual([125])
  })

  it("[FOLLOW-011|test|steady-starts-over] forgets earlier endings after ten seconds live without a break", async () => {
    const { gateway, loop, timing } = follow()
    const liveAgain = async (change: number) => {
      gateway.tell(start(change))
      await turn()
    }
    void (async () => {
      for await (const _ of loop);
    })()
    gateway.end({ again: true })
    timing.pass(250)
    gateway.end({ again: true })
    timing.pass(500)
    await liveAgain(1)
    timing.pass(6_000)
    gateway.connect(false)
    gateway.connect(true)
    await liveAgain(2)
    timing.pass(6_000)
    gateway.end({ again: true })
    expect(timing.waits()).toEqual([1_000])
    timing.pass(1_000)
    await liveAgain(3)
    timing.pass(10_000)
    gateway.end({ again: true })
    expect(timing.waits()).toEqual([250])
  })

  it("[FOLLOW-011|test|unanswered-open] stops an open that is not answered and tries again", () => {
    const { gateway, loop, timing } = follow()
    void loop.next()
    gateway.leaveUnanswered()
    expect(gateway.served.size).toBe(0)
    timing.pass(250)
    expect(gateway.opened).toHaveLength(2)
    expect(gateway.strayStops).toEqual([])
  })

  it("[FOLLOW-011|test|slow-caller] stops at the seventeenth waiting change, and goes on after the sixteenth", async () => {
    const { gateway, loop } = follow({ after: "0" })
    gateway.whenOpened = () => {
      gateway.whenOpened = undefined
      gateway.tell({ place: "0" })
    }
    const first = loop.next()
    gateway.tell(placed(1))
    await first
    for (let change = 2; change <= 18; change++) gateway.tell(placed(change))
    expect(gateway.served.size).toBe(0)
    expect((await value(loop.next())).changes).toHaveLength(16)
    expect(gateway.opened).toEqual([
      { open: 1, after: "0" },
      { open: 2, after: "17" },
    ])
    expect(gateway.strayStops).toEqual([])
  })

  it("[FOLLOW-011|test|cut-later-start] goes on inside a later start that was cut", async () => {
    const { gateway, loop } = follow({ after: "a" })
    const next = loop.next()
    gateway.tell({ change: 1, place: "b1", whole: true, more: true })
    gateway.connect(false)
    gateway.connect(true)
    expect(gateway.opened.at(-1)).toEqual({ open: 2, after: "b1" })
    gateway.tell(placed(2))
    expect(await value(next)).toEqual({
      start: true,
      changes: [1, 2],
      more: false,
      place: "2",
    })
  })

  it("[FOLLOW-007|test|shown-before] gives even its first start in one piece to a caller that shows a copy", async () => {
    const { gateway, loop, states } = follow({ shown: true })
    const next = loop.next()
    expect(gateway.opened).toEqual([{ open: 1, after: undefined }])
    gateway.tell({ change: 1, place: "a1", whole: true, more: true })
    gateway.tell({ change: 2, place: "a2" })
    expect(await value(next)).toEqual({
      start: true,
      changes: [1, 2],
      more: false,
      place: "a2",
    })
    expect(states).toEqual(["catching up"])
  })

  it("[FOLLOW-011|test|told-while-opening] takes what comes before the open returns", async () => {
    const { gateway, loop } = follow()
    gateway.whenOpened = () => {
      gateway.whenOpened = undefined
      gateway.tell(start(1), placed(2))
      gateway.connect(false)
      gateway.connect(true)
    }
    expect(await value(loop.next())).toEqual({
      start: true,
      changes: [1, 2],
      more: false,
      place: "2",
    })
    expect(gateway.opened).toEqual([
      { open: 1, after: undefined },
      { open: 2, after: "2" },
    ])
  })

  it("[FOLLOW-011|test|refused] throws a refusal after what came before it, once", async () => {
    const setup = follow()
    const { gateway, loop } = setup
    const first = loop.next()
    gateway.tell(start(1))
    await first
    gateway.tell(placed(2))
    gateway.end({ again: false, refusal: { code: "deleted" } })
    expect(await value(loop.next())).toEqual({
      start: false,
      changes: [2],
      more: false,
      place: "2",
    })
    await expect(loop.next()).rejects.toEqual({ code: "deleted" })
    expect(await loop.next()).toEqual({ done: true, value: undefined })
    setup.nothingLeft()
  })

  it("[FOLLOW-011|test|offline-start] waits for a first connection", () => {
    const { gateway, loop, states } = follow({ after: "7" }, false)
    void loop.next()
    expect(states).toEqual(["waiting"])
    expect(gateway.opened).toEqual([])
    gateway.connect(true)
    expect(gateway.opened).toEqual([{ open: 1, after: "7" }])
  })
})

describe("a connection that misbehaves", () => {
  it("[FOLLOW-013|test|ends-at-once] keeps trying when an open ends before it returns", async () => {
    const { gateway, loop, timing } = follow()
    gateway.whenOpened = () => gateway.end({ again: true })
    const first = loop.next()
    expect(timing.waits()).toEqual([250])
    timing.pass(250)
    expect(timing.waits()).toEqual([500])
    gateway.whenOpened = () => gateway.leaveUnanswered()
    timing.pass(500)
    expect(timing.waits()).toEqual([1_000])
    gateway.whenOpened = () => gateway.tell(start(1))
    timing.pass(1_000)
    expect(await value(first)).toEqual({
      start: true,
      changes: [1],
      more: false,
      place: "1",
    })
    expect(gateway.opened).toHaveLength(4)
  })

  it("[FOLLOW-013|test|gone-for-good] throws why, after what waited", async () => {
    const setup = follow()
    const { gateway, loop } = setup
    const first = loop.next()
    gateway.tell(start(1))
    await first
    gateway.tell(placed(2))
    gateway.giveUp({ code: "signed_out" })
    expect(await value(loop.next())).toEqual({
      start: false,
      changes: [2],
      more: false,
      place: "2",
    })
    await expect(loop.next()).rejects.toEqual({ code: "signed_out" })
    expect(await loop.next()).toEqual({ done: true, value: undefined })
    setup.nothingLeft()
  })

  it.each(["watch", "open", "stop", "unwatch"] as const)(
    "[FOLLOW-013|test|throws] leaves nothing when %s throws",
    async (call) => {
      const setup = follow()
      const { gateway, loop } = setup
      const broken = new Error("broken")
      gateway.breaks[call] = broken
      const first = loop.next()
      if (call === "stop" || call === "unwatch") {
        await loop.return()
        expect(await first).toEqual({ done: true, value: undefined })
        if (call === "stop") gateway.served.clear()
      } else {
        await expect(first).rejects.toBe(broken)
      }
      expect(await loop.next()).toEqual({ done: true, value: undefined })
      setup.nothingLeft()
    },
  )

  it("[FOLLOW-013|test|clock-throws] throws what the clock threw, and leaves", async () => {
    const setup = follow()
    const first = setup.loop.next()
    setup.timing.broken = new Error("no timers")
    setup.gateway.end({ again: true })
    await expect(first).rejects.toThrow("no timers")
    expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
    setup.nothingLeft()
  })

  it("[FOLLOW-013|test|refused-unwatch-throws] throws the refusal, not what unwatch threw", async () => {
    const setup = follow()
    setup.gateway.breaks.unwatch = new Error("broken")
    const first = setup.loop.next()
    setup.gateway.end({ again: false, refusal: { code: "deleted" } })
    await expect(first).rejects.toEqual({ code: "deleted" })
    expect(await setup.loop.next()).toEqual({ done: true, value: undefined })
    setup.nothingLeft()
  })

  it("[FOLLOW-013|test|lost-by-stopping] keeps what a stop tells it", async () => {
    const { gateway, loop, states } = follow({ after: "0" })
    const first = loop.next()
    gateway.tell(placed(1))
    await first
    gateway.whenStopped = () => gateway.connect(false)
    for (let change = 2; change <= 18; change++) gateway.tell(placed(change))
    await loop.next()
    void loop.next()
    expect(states.at(-1)).toBe("waiting")
    expect(gateway.opened).toHaveLength(1)
  })

  it("[FOLLOW-013|test|stop-leaves-again] stops once when stopping makes the caller leave", async () => {
    const setup = follow()
    const { gateway, loop } = setup
    void loop.next()
    let stops = 0
    gateway.whenStopped = () => {
      stops += 1
      if (stops < 5) void loop.return()
    }
    await loop.return()
    expect(stops).toBe(1)
    setup.nothingLeft()
  })

  it("[FOLLOW-013|test|late-frames] drops what an earlier open still tells", async () => {
    const { gateway, loop, states } = follow()
    const first = loop.next()
    const early = gateway.served.get(1)
    gateway.connect(false)
    gateway.connect(true)
    early?.part(start(9))
    early?.ended({ again: false, refusal: { code: "deleted" } })
    early?.unanswered()
    expect(gateway.served.size).toBe(1)
    expect(states.at(-1)).toBe("opening")
    gateway.tell(start(1))
    expect(await value(first)).toEqual({
      start: true,
      changes: [1],
      more: false,
      place: "1",
    })
  })
})

describe("any order of events", () => {
  const dice = (seed: number) => () => {
    seed = (seed + 0x6d2b79f5) | 0
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed)
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4_294_967_296
  }

  async function run(seed: number) {
    const roll = dice(seed)
    const { gateway, timing, loop, states, nothingLeft } = follow()
    let log = [1, 2]
    let history = 0
    let shown: number[] = []
    const sent = new Map<number, number>()
    const place = (at: number) => `${history}/${at}`
    const send = () => {
      const open = gateway.newest()
      if (open === undefined) return
      const after = gateway.opened[open - 1]?.after
      const at =
        sent.get(open) ??
        (after?.startsWith(`${history}/`) ? Number(after.split("/")[1]) : undefined)
      if (at === undefined) {
        sent.set(open, log.length)
        log.forEach((change, index) =>
          gateway.tell({
            change,
            ...(index === 0 ? { whole: true } : {}),
            ...(index + 1 < log.length ? { more: true } : { place: place(log.length) }),
          }),
        )
      } else if (at < log.length) {
        sent.set(open, at + 1)
        const change = log[at]
        gateway.tell({
          ...(change === undefined ? {} : { change }),
          place: place(at + 1),
          ...(at + 1 < log.length ? { more: true } : {}),
        })
      } else if (!sent.has(open)) {
        sent.set(open, at)
        gateway.tell({ place: place(at) })
      }
    }
    const logs = [log]
    let reading = false
    const wrong: number[][] = []
    const read = () => {
      if (reading) return
      reading = true
      void loop.next().then(({ value: taken }) => {
        reading = false
        if (!taken) return
        shown = taken.start ? [...taken.changes] : [...shown, ...taken.changes]
        const whole = logs.some((one) => shown.every((change, at) => one[at] === change))
        if (!whole) wrong.push(shown)
      })
    }
    const events = [
      () => log.push(log.length + 1 + history * 100),
      () => log.push(log.length + 1 + history * 100),
      send,
      send,
      send,
      read,
      read,
      () => gateway.connect(!gateway.isConnected()),
      () => gateway.end({ again: true }),
      () => gateway.leaveUnanswered(),
      () => timing.pass(300),
      () => {
        history += 1
        log = log.map((_, index) => index + 1 + history * 100)
        logs.push(log)
        gateway.end({ again: true })
      },
    ]
    for (let step = 0; step < 60; step++) {
      events[Math.floor(roll() * events.length)]?.()
      if (roll() < 0.5) await turn()
    }
    gateway.connect(true)
    for (let step = 0; step < log.length + 10; step++) {
      timing.pass(10_000)
      send()
      read()
      await turn()
    }
    expect(shown).toEqual(log)
    expect(wrong).toEqual([])
    expect(states.at(-1)).toBe("live")
    expect(gateway.served.size).toBe(1)
    await loop.return()
    nothingLeft()
  }

  it("[FOLLOW-012|test|seeded-orders] shows exactly the stored changes in the end, whatever happened before", async () => {
    for (let seed = 1; seed <= 1_000; seed++) {
      await run(seed).catch((error: unknown) => {
        throw new Error(`seed ${seed}`, { cause: error })
      })
    }
  })
})
