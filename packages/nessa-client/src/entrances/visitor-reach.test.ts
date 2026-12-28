import { describe, expect, it, vi } from "vitest"
import { Refusal } from "../application/call-errors.js"
import { GUEST_RETRY_MAX_MS, type GuestReachView } from "../application/guest-reach.js"
import type { VisitorConnectOptions } from "../application/options.js"
import { visitorDial, visitorProofBytes } from "../application/visitor-dial.js"
import type { VisitorOffer } from "../generated/product.js"
import type { Wire, WireEvents } from "../ports/wire.js"
import {
  visitorOffers,
  visitorReaches,
  type VisitorHome,
} from "../presentation/visitor-reach.js"
import { DialedWire } from "../transport/dialed-wire.js"
import { newWindowKey } from "../transport/window-key.js"

const NONCE = "ab".repeat(32)
const bytes = (hex: string) =>
  Uint8Array.from((hex.match(/../g) ?? []).map((pair) => Number.parseInt(pair, 16)))

function offer(organization: string, offerRevision = 1): VisitorOffer {
  return {
    organization: { organization, name: organization.toUpperCase() },
    subject: { kind: "person", id: "ada", organizationId: "home" },
    offerRevision,
  }
}

describe("proving a dial", () => {
  it("signs the origin, the challenge, whom it is for and the offer", async () => {
    const team = {
      subject: { kind: "group" as const, id: "design", organizationId: "home" },
      offerRevision: 258,
    }
    const key = await newWindowKey()
    const proof = await visitorDial(key, "https://b.example", team).prove(NONCE)
    expect(proof).toMatchObject({
      windowKey: key.publicKey,
      subject: { kind: "team", organization: "home", group: "design" },
      offerRevision: 258,
    })
    const text = (value: string) => [...new TextEncoder().encode(value)]
    const framed = (value: string) => [0, value.length, ...text(value)]
    const signed = Uint8Array.from([
      ...text("nessa-visitor-dial/v1"),
      ...framed("https://b.example"),
      ...Array<number>(32).fill(0xab),
      2,
      ...framed("home"),
      ...framed("design"),
      ...[0, 0, 0, 0, 0, 0, 1, 2],
    ])
    const held = await crypto.subtle.importKey(
      "raw",
      bytes(key.publicKey),
      "Ed25519",
      true,
      ["verify"],
    )
    expect(
      await crypto.subtle.verify("Ed25519", held, bytes(proof.signature), signed),
    ).toBe(true)
  })

  it("refuses a challenge that is not one", () => {
    const person = { kind: "person" as const, person: "ada" }
    expect(() => visitorProofBytes("https://b.example", "zz", person, 1)).toThrow()
  })
})

class FakeWire implements Wire {
  isOpen = true
  sent: string[] = []
  events!: WireEvents
  listen(events: WireEvents) {
    this.events = events
  }
  async opened() {}
  send(text: string) {
    this.sent.push(text)
  }
  close() {
    this.isOpen = false
    this.events.closed(1000, "")
  }
}

describe("a dialed connection", () => {
  const challenge = JSON.stringify({
    type: "event",
    event: "visitor.challenge",
    payload: { nonce: NONCE },
  })
  const answered = (ok: boolean) =>
    JSON.stringify({ type: "res", id: "visitor.prove", ok })
  function dialed() {
    const inner = new FakeWire()
    const told: string[] = []
    const closed: number[] = []
    const prove = vi.fn(async () => ({
      windowKey: "k",
      subject: { kind: "person" as const, person: "ada" },
      offerRevision: 1,
      signature: "s",
    }))
    const wire = new DialedWire(inner, { prove })
    wire.listen({ text: (raw) => told.push(raw), closed: (code) => closed.push(code) })
    return { inner, told, closed, prove }
  }

  it("proves its key first, then is an ordinary connection", async () => {
    const { inner, told, closed, prove } = dialed()
    inner.events.text(challenge)
    await vi.waitFor(() => expect(inner.sent).toHaveLength(1))
    expect(prove).toHaveBeenCalledWith(NONCE)
    expect(JSON.parse(inner.sent[0]!)).toMatchObject({
      type: "req",
      method: "visitor.prove",
      params: { windowKey: "k", signature: "s" },
    })
    inner.events.text(answered(true))
    expect(told).toEqual([])
    inner.events.text("hello")
    expect(told).toEqual(["hello"])
    expect(closed).toEqual([])
  })

  it("closes on a refused proof or on anything else first", async () => {
    const refused = dialed()
    refused.inner.events.text(challenge)
    await vi.waitFor(() => expect(refused.inner.sent).toHaveLength(1))
    refused.inner.events.text(answered(false))
    expect(refused.closed).toEqual([1000])
    const other = dialed()
    other.inner.events.text("hello")
    expect(other.closed).toEqual([1000])
    expect(other.told).toEqual([])
  })
})

class Session {
  statements: string[] = []
  private closed: ((error: Error) => void)[] = []
  sharing = {
    refreshGuest: async ({ statement }: { statement: string }) => {
      this.statements.push(statement)
      return { untilMs: 0 }
    },
  }
  onClose(handler: (error: Error) => void) {
    this.closed.push(handler)
    return () => {}
  }
  close() {
    this.end()
  }
  end() {
    for (const handler of this.closed.splice(0)) handler(new Error("closed"))
  }
}

function world() {
  let vouched = 0
  const offered = { items: [offer("b")], complete: true }
  const home = {
    id: "home#1",
    organization: {
      listVisitorOffers: vi.fn(async () => ({
        items: offered.items,
        serverNowMs: 0,
        complete: offered.complete,
      })),
      attestVisitor: vi.fn(async () => ({
        statement: `s${++vouched}`,
        untilMs: 300_000,
        origin: "https://b.example",
        serverNowMs: 0,
      })),
    },
  }
  const signedIn = { homes: [home] as never[], away: [] as string[] }
  const views: (GuestReachView<Session> | undefined)[] = []
  const sessions: Session[] = []
  const connected: VisitorConnectOptions[] = []
  let refuses = false
  const reaches = visitorReaches<Session>(
    {
      homes: async () => signedIn,
      key: async () => ({ publicKey: "k", sign: async () => "s" }),
      connect: {
        role: "surface",
        surface: { kind: "desktop", instance: "w" },
        client: { id: "w" },
      } as never,
      changed: (_, view) => views.push(view),
    },
    async (options) => {
      connected.push(options)
      if (refuses) throw new Error("not reached")
      const session = new Session()
      sessions.push(session)
      return session
    },
  )
  const read = (...items: string[]) =>
    reaches.read({
      items: items.map((gatewayKey) => ({ gatewayKey, through: home.id })),
    })
  return {
    signedIn,
    offered,
    home,
    views,
    sessions,
    connected,
    reaches,
    read,
    refuse: (value: boolean) => (refuses = value),
  }
}

async function settle(ms = 0) {
  for (let turn = 0; turn < 20; turn += 1) await new Promise(setImmediate)
  if (ms > 0) await vi.advanceTimersByTimeAsync(ms)
  for (let turn = 0; turn < 20; turn += 1) await new Promise(setImmediate)
}

describe("visiting another organization", () => {
  const timed = (run: () => Promise<void>) => async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] })
    try {
      await run()
    } finally {
      vi.useRealTimers()
    }
  }

  it(
    "[VISIT-017|test|dials-with-the-newest-offer] dials the vouched address with the newest offer",
    timed(async () => {
      const at = world()
      at.offered.items = [offer("b", 7)]
      at.read("b")
      await settle()
      expect(at.views.at(-1)?.shown).toBe("live")
      const [options] = at.connected
      expect(options?.url).toBe("wss://b.example/visitor/session")
      expect(options?.auth).toEqual({ credential: "s1" })
      expect((await options!.dial.prove(NONCE)).offerRevision).toBe(7)
      await at.reaches.stop()
    }),
  )

  it(
    "[VISIT-017|test|refreshes-before-expiry] renews its statement on the open connection before it runs out",
    timed(async () => {
      const at = world()
      at.read("b")
      await settle()
      await settle(150_000)
      expect(at.sessions).toHaveLength(1)
      expect(at.sessions[0]!.statements).toEqual(["s2"])
      expect(at.views.at(-1)?.shown).toBe("live")
      await at.reaches.stop()
    }),
  )

  async function endedVisit() {
    const at = world()
    at.read("b")
    await settle()
    at.offered.items = []
    at.sessions[0]!.end()
    await settle()
    return at
  }

  it(
    "[VISIT-017|test|offer-gone-ends] ends once nothing is offered",
    timed(async () => {
      const at = await endedVisit()
      expect(at.views.at(-1)?.shown).toBe("ended")
      expect(at.connected).toHaveLength(1)
      await at.reaches.stop()
    }),
  )

  it(
    "[VISIT-017|test|offered-again-starts-again] starts again when something is offered again",
    timed(async () => {
      const at = await endedVisit()
      at.offered.items = [offer("b", 2)]
      at.read("b")
      await settle()
      expect(at.views.at(-1)?.shown).toBe("live")
      expect(at.sessions).toHaveLength(2)
      await at.reaches.stop()
    }),
  )

  it(
    "[VISIT-017|test|refused-dial-waits] waits and dials again while the other organization does not let it in",
    timed(async () => {
      const at = world()
      at.refuse(true)
      at.read("b")
      await settle()
      await settle(1000)
      expect(at.views.at(-1)?.shown).toBe("opening")
      const tried = at.connected.length
      expect(tried).toBeGreaterThan(1)
      at.refuse(false)
      await settle(GUEST_RETRY_MAX_MS)
      expect(at.views.at(-1)?.shown).toBe("live")
      await at.reaches.stop()
    }),
  )

  it(
    "[VISIT-017|test|unread-home-ends-nothing] keeps trying soon, and ends nothing, while a home was not read",
    timed(async () => {
      const at = world()
      at.read("b")
      await settle()
      at.offered.items = []
      at.offered.complete = false
      await settle(150_000)
      expect(at.sessions[0]!.statements).toEqual([])
      expect(at.views.at(-1)?.shown).toBe("live")
      at.offered.items = [offer("b")]
      await settle(1000)
      expect(at.sessions[0]!.statements).toEqual(["s2"])
      expect(at.sessions).toHaveLength(1)
      await at.reaches.stop()
    }),
  )

  it(
    "[VISIT-017|test|ends-with-its-sign-in] ends once the sign-in it was made through is gone, whoever is signed in there now",
    timed(async () => {
      const at = world()
      at.read("b")
      await settle()
      at.signedIn.homes = []
      at.signedIn.away = [at.home.id]
      await settle(150_000)
      expect(at.views.at(-1)?.shown).toBe("live")
      const another = { ...at.home, id: "home#2" }
      at.signedIn.homes = [another] as never[]
      at.signedIn.away = []
      await settle(1000)
      expect(at.views.at(-1)?.shown).toBe("ended")
      at.reaches.read({ items: [{ gatewayKey: "b", through: another.id }] })
      await settle()
      expect(at.views.at(-1)?.shown).toBe("live")
      expect(at.sessions).toHaveLength(2)
      await at.reaches.stop()
    }),
  )

  it(
    "starts over at once when the read names another sign-in",
    timed(async () => {
      const at = world()
      at.read("b")
      await settle()
      const another = { ...at.home, id: "home#2" }
      at.signedIn.homes = [another] as never[]
      at.reaches.read({ items: [{ gatewayKey: "b", through: another.id }] })
      expect(at.views.at(-1)).toBeUndefined()
      await settle()
      expect(at.sessions).toHaveLength(2)
      await at.reaches.stop()
    }),
  )

  it("lists what every home offers, and nothing from a home that takes nothing in", async () => {
    const at = world()
    at.offered.items = [offer("b"), offer("c")]
    const refusing = (code: string) => ({
      id: code,
      organization: {
        listVisitorOffers: async () => {
          throw new Refusal("visitors.listOffers", code, "no", {
            message: "",
            listed: true,
          })
        },
        attestVisitor: vi.fn(),
      },
    })
    const homes = [refusing("sharing_in_off"), at.home, at.home] as VisitorHome[]
    const listed = async (homes: VisitorHome[], away: string[] = []) => {
      const read = await visitorOffers({ homes, away })
      const names = read.items.map(
        ({ home, offer: each }) => `${home.id} ${each.organization.organization}`,
      )
      return [names, read.unread]
    }
    const once = ["home#1 b", "home#1 c"]
    expect(await listed(homes)).toEqual([[...once, ...once], []])
    const unread = [refusing("view_too_old"), at.home] as VisitorHome[]
    expect(await listed(unread)).toEqual([once, ["view_too_old"]])
    expect(await listed([at.home] as VisitorHome[], ["x"])).toEqual([once, ["x"]])
  })
})
