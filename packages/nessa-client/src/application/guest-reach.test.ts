import { describe, expect, it } from "vitest"
import {
  GuestReaches,
  guestReachOutcome,
  GUEST_AWAY_PAUSE_MS,
  guestRefreshDelay,
  type GuestReachPorts,
  type GuestReachView,
} from "./guest-reach.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { NessaRpcError } from "../ports/rpc-error.js"

type Session = {
  id: number
  close: (error: unknown) => void
  closed: Promise<unknown>
  ended: boolean
}

type Pending<T> = { resolve: (value: T) => void; reject: (error: unknown) => void }

function deferred<T>() {
  let pending!: Pending<T>
  const promise = new Promise<T>((resolve, reject) => {
    pending = { resolve, reject }
  })
  return { promise, ...pending }
}

const UNTIL_MS = 300_000
const REFRESH_MS = guestRefreshDelay({ untilMs: UNTIL_MS, serverNowMs: 0 })
const offers = (...keys: string[]) => ({
  items: keys.map((gatewayKey, index) => ({
    offerId: `o${index}`,
    gatewayKey,
    from: "p",
    subject: { kind: "person" as const, id: "t" },
    offeredAtMs: 0,
  })),
})

const closedWith = (code: number) => new NessaConnectionClosedError(code, "")

class Fake implements GuestReachPorts<Session> {
  calls: string[] = []
  attests: Array<Pending<string>> = []
  dials: Array<Pending<string>> = []
  opens: Array<Pending<Session>> = []
  waits: Array<{ ms: number } & Pending<void>> = []
  sessions: Session[] = []
  outcome = guestReachOutcome
  startsAgain = false
  async guestKey() {
    this.calls.push("key")
    return "g"
  }
  attest(gatewayKey: string) {
    this.calls.push(`attest ${gatewayKey}`)
    const next = deferred<string>()
    this.attests.push(next)
    return next.promise.then((statement) => ({
      statement,
      untilMs: UNTIL_MS,
      serverNowMs: 0,
    }))
  }
  dial(gatewayKey: string, statement: string) {
    this.calls.push(`dial ${gatewayKey} ${statement}`)
    const next = deferred<string>()
    this.dials.push(next)
    return next.promise
  }
  async hangUp(gatewayKey: string) {
    this.calls.push(`hangUp ${gatewayKey}`)
  }
  open(path: string) {
    this.calls.push(`open ${path}`)
    const next = deferred<Session>()
    this.opens.push(next)
    return next.promise
  }
  closed(session: Session) {
    return session.closed
  }
  close(session: Session) {
    session.ended = true
    session.close(closedWith(1000))
  }
  wait(ms: number, signal: AbortSignal) {
    const next = deferred<void>()
    signal.addEventListener("abort", () => next.reject(signal.reason), { once: true })
    this.waits.push({ ms, ...next })
    return next.promise
  }
  session(): Session {
    const closed = deferred<unknown>()
    const session = {
      id: this.sessions.length,
      close: closed.resolve,
      closed: closed.promise,
      ended: false,
    }
    this.sessions.push(session)
    return session
  }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

function reaches(fake: Fake) {
  const views = new Map<string, GuestReachView<Session> | undefined>()
  const reach = new GuestReaches(fake, (key, view) => views.set(key, view))
  return { reach, views }
}

async function live(fake: Fake, statement = "s1") {
  await settle()
  fake.attests.at(-1)!.resolve(statement)
  await settle()
  fake.dials.at(-1)!.resolve("/guest/k/session")
  await settle()
  const session = fake.session()
  fake.opens.at(-1)!.resolve(session)
  await settle()
  return session
}

describe("guest reach", () => {
  it("signs, dials and opens the bridge, then shows it live", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    const session = await live(fake)
    expect(fake.calls).toEqual(["key", "attest k", "dial k s1", "open /guest/k/session"])
    expect(views.get("k")).toEqual({ shown: "live", session })
  })

  it("a read that no longer reaches the gateway hangs up, closes the bridge and drops a late answer", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    const session = await live(fake)
    reach.read(offers())
    await settle()
    expect(session.ended).toBe(true)
    expect(fake.calls.at(-1)).toBe("hangUp k")
    expect(views.get("k")).toBeUndefined()
    reach.read(offers("k"))
    await settle()
    fake.attests[0]!.resolve("late")
    await settle()
    expect(fake.calls.filter((call) => call.startsWith("dial"))).toEqual(["dial k s1"])
  })

  it("stopping hangs up every reach, live or with its dial still answering", async () => {
    const fake = new Fake()
    const { reach } = reaches(fake)
    reach.read(offers("k", "m"))
    await settle()
    fake.attests[0]!.resolve("s1")
    fake.attests[1]!.resolve("s2")
    await settle()
    fake.dials[0]!.resolve("/guest/k/session")
    await settle()
    const session = fake.session()
    fake.opens[0]!.resolve(session)
    await settle()
    const stopped = reach.stop()
    await settle()
    expect(fake.calls).not.toContain("hangUp m")
    fake.dials[1]!.resolve("/guest/m/session")
    await stopped
    expect(session.ended).toBe(true)
    expect(fake.calls.filter((call) => call.startsWith("hangUp")).sort()).toEqual([
      "hangUp k",
      "hangUp m",
    ])
    expect(fake.calls.filter((call) => call.startsWith("open"))).toEqual([
      "open /guest/k/session",
    ])
  })

  it("an answer for an earlier generation never dials", async () => {
    const fake = new Fake()
    const { reach } = reaches(fake)
    reach.read(offers("k"))
    await settle()
    reach.read(offers())
    reach.read(offers("k"))
    await settle()
    fake.attests[0]!.resolve("old")
    await settle()
    expect(fake.calls.filter((call) => call.startsWith("dial"))).toEqual([])
    fake.attests[1]!.resolve("new")
    await settle()
    expect(fake.calls.filter((call) => call.startsWith("dial"))).toEqual(["dial k new"])
  })

  it("a reach that comes back while the old one still waits on its statement starts only after the old one hung up", async () => {
    const fake = new Fake()
    const { reach } = reaches(fake)
    reach.read(offers("k"))
    await settle()
    reach.read(offers())
    reach.read(offers("k"))
    await settle()
    expect(fake.attests.length).toBe(1)
    fake.attests[0]!.resolve("old")
    await settle()
    await settle()
    expect(fake.calls).toContain("hangUp k")
    expect(fake.attests.length).toBe(2)
    fake.attests[1]!.resolve("new")
    await settle()
    fake.dials.at(-1)!.resolve("/guest/k/session")
    await settle()
    const order = fake.calls.filter((call) => /^(hangUp|dial|open)/.test(call))
    expect(order).toEqual(["hangUp k", "dial k new", "open /guest/k/session"])
  })

  it("guest_ended ends the generation and a read that still reaches the gateway does not restart it", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    const session = await live(fake)
    session.close(closedWith(4013))
    await settle()
    expect(views.get("k")).toEqual({ shown: "ended" })
    const before = fake.calls.length
    reach.read(offers("k"))
    await settle()
    expect(fake.calls.length).toBe(before)
  })

  it("guest_away shows away, pauses, then signs again", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    await live(fake)
    fake.sessions[0]!.close(closedWith(4011))
    await settle()
    expect(views.get("k")).toEqual({ shown: "away" })
    const pause = fake.waits.find((wait) => wait.ms === GUEST_AWAY_PAUSE_MS)!
    pause.resolve()
    await settle()
    expect(views.get("k")).toEqual({ shown: "opening" })
    expect(fake.calls.filter((call) => call.startsWith("attest")).length).toBe(2)
  })

  it("guest_retry signs again at once, and a second retry in a row backs off", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    await settle()
    fake.attests[0]!.resolve("s1")
    await settle()
    fake.dials[0]!.resolve("/guest/k/session")
    await settle()
    fake.opens[0]!.reject(closedWith(4012))
    await settle()
    expect(views.get("k")).toEqual({ shown: "opening" })
    expect(fake.attests.length).toBe(2)
    fake.attests[1]!.reject(new NessaRpcError("unavailable", ""))
    await settle()
    expect(fake.attests.length).toBe(2)
    expect(fake.waits.at(-1)!.ms).toBe(1000)
  })

  it("no_offer, organization_not_linked and guest_limit_reached end the generation", async () => {
    for (const code of ["no_offer", "organization_not_linked", "guest_limit_reached"]) {
      const fake = new Fake()
      const { reach, views } = reaches(fake)
      reach.read(offers("k"))
      await settle()
      if (code === "no_offer") {
        fake.attests[0]!.reject(new NessaRpcError(code, ""))
      } else {
        fake.attests[0]!.resolve("s1")
        await settle()
        fake.dials[0]!.reject(new NessaRpcError(code, ""))
      }
      await settle()
      expect(views.get("k")).toEqual({ shown: "ended" })
    }
  })

  it("a statement refusal signs again once and a second one ends the generation", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    await settle()
    fake.attests[0]!.resolve("s1")
    await settle()
    fake.dials[0]!.reject(new NessaRpcError("statement_expired", ""))
    await settle()
    expect(fake.attests.length).toBe(2)
    fake.attests[1]!.resolve("s2")
    await settle()
    fake.dials[1]!.reject(new NessaRpcError("statement_expired", ""))
    await settle()
    expect(views.get("k")).toEqual({ shown: "ended" })
  })

  it("a refresh tick signs and dials again while the bridge stays live", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    const session = await live(fake)
    const tick = fake.waits.find((wait) => wait.ms === REFRESH_MS)!
    tick.resolve()
    await settle()
    fake.attests.at(-1)!.resolve("s2")
    await settle()
    fake.dials.at(-1)!.resolve("/guest/k/session")
    await settle()
    expect(fake.calls.filter((call) => call.startsWith("dial"))).toEqual([
      "dial k s1",
      "dial k s2",
    ])
    expect(views.get("k")).toEqual({ shown: "live", session })
    expect(fake.calls.filter((call) => call.startsWith("open")).length).toBe(1)
  })

  it("a refresh refused with no_offer closes the bridge and ends the generation", async () => {
    const fake = new Fake()
    const { reach, views } = reaches(fake)
    reach.read(offers("k"))
    const session = await live(fake)
    fake.waits.find((wait) => wait.ms === REFRESH_MS)!.resolve()
    await settle()
    fake.attests.at(-1)!.reject(new NessaRpcError("no_offer", ""))
    await settle()
    expect(session.ended).toBe(true)
    expect(views.get("k")).toEqual({ shown: "ended" })
  })

  it("classifies closes and refusals", () => {
    expect(guestReachOutcome(closedWith(4011))).toBe("away")
    expect(guestReachOutcome(closedWith(4012))).toBe("retry")
    expect(guestReachOutcome(closedWith(4013))).toBe("ended")
    expect(guestReachOutcome(closedWith(1006))).toBe("retry")
    expect(guestReachOutcome(closedWith(4999))).toBe("ended")
    expect(guestReachOutcome(closedWith(1001))).toBe("retry")
    expect(guestReachOutcome(closedWith(4002))).toBe("ended")
    expect(guestReachOutcome(new NessaRpcError("statement_other_key", ""))).toBe("ended")
    expect(guestReachOutcome(new NessaRpcError("statement_expired", ""))).toBe(
      "statement",
    )
    expect(guestReachOutcome(new NessaRpcError("unavailable", ""))).toBe("retry")
    expect(guestReachOutcome(new NessaRpcError("busy", ""))).toBe("retry")
    expect(guestReachOutcome(new Error("bug"))).toBe("ended")
  })

  it.each([
    ["busy", "retry"],
    ["unavailable", "retry"],
    ["unavailable", "retry"],
    ["statement_expired", "statement"],
    ["no_offer", "ended"],
  ])("reads a refusal %s from a call as %s", (code, outcome) => {
    const refused = new NessaRpcError(code, "")
    const refusal = new Refusal("guests.dial", code, "no", { message: "", listed: true })
    expect(guestReachOutcome(refusal)).toBe(outcome)
    expect(
      guestReachOutcome(new CallFailed("guests.dial", "lost", "no", { cause: refused })),
    ).toBe(outcome)
  })

  it("signs again halfway through what is left of the statement by the organization's clock, never sooner than a second", () => {
    expect(REFRESH_MS).toBe(150_000)
    expect(
      guestRefreshDelay({ untilMs: 9_000_300_000, serverNowMs: 9_000_000_000 }),
    ).toBe(150_000)
    expect(guestRefreshDelay({ untilMs: 1_500, serverNowMs: 1_000 })).toBe(1_000)
  })
})
