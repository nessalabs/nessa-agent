import type { SessionSummary } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import type { GuestChat } from "../../workspace"
import type { Share, SharesRead } from "../model/shares"
import { offeredGateways } from "../model/reached"
import {
  lastingGatewayId,
  reachedGatewayId,
  reachedGateways,
  type GuestSource,
  type ReachView,
  type ReachedPorts,
} from "./reached-gateways"

const chat: Share = {
  work: { kind: "session", id: "c1" },
  subject: { kind: "person", id: "kai", organizationId: "acme" },
  access: "comment",
  ended: false,
  revision: 1,
  title: "Spacing tokens",
  owner: { kind: "person", id: "saurav" },
}

interface Session {
  readonly id: string
  readonly lent?: true
  readonly closed?: true
}

class FakeSource implements GuestSource {
  told: (readonly GuestChat[])[] = []
  disposed = false
  refused = new Set<(conversationId: string, refusal: unknown) => void>()
  constructor(readonly connect: () => Promise<Session>) {}
  guests(chats: readonly GuestChat[]) {
    this.told.push(chats)
  }
  onGuestRefused(listener: (conversationId: string, refusal: unknown) => void) {
    this.refused.add(listener)
    return () => this.refused.delete(listener)
  }
  dispose() {
    this.disposed = true
  }
}

function setup() {
  let offered: { gatewayKey: string; title?: string }[] = []
  let changed: ((key: string, view: ReachView<Session> | undefined) => void) | undefined
  const read: string[] = []
  const answers: {
    session: Session
    pages: number
    resolve: (value: SharesRead) => void
  }[] = []
  const chatAsks: {
    session: Session
    channelId: string
    resolve: (value: { rows: readonly SessionSummary[]; complete: boolean }) => void
    reject: (error: unknown) => void
  }[] = []
  let organizationId = "org"
  let unread: readonly string[] = []
  let link: "linked" | "unlinked" | "unreachable" = "linked"
  const sources: FakeSource[] = []
  const sourceIds: string[] = []
  const log: string[] = []
  let ending: Promise<void> = Promise.resolve()
  const stop = vi.fn(async () => {
    log.push("stop")
    await ending
    log.push("stopped")
  })
  const ports: ReachedPorts<Session, FakeSource> = {
    organization: async () =>
      link !== "linked"
        ? link
        : {
            id: organizationId,
            offers: async () => ({
              items: offeredGateways(
                organizationId,
                offered.map((offer) => ({ from: "saurav", ...offer })),
              ).map((offer) => ({ ...offer, through: `home-${offer.gatewayKey}` })),
              unread,
            }),
            reaches: (told) => {
              log.push("start")
              changed = told
              return {
                read: (offers) =>
                  read.push(offers.items.map((offer) => offer.gatewayKey).join()),
                stop,
              }
            },
          },
    lend: (session) => ({ ...session, lent: true }),
    open: (session) => !session.closed,
    onOrganizations: () => () => {},
    received: (session, pages) =>
      new Promise((resolve) => answers.push({ session, pages, resolve })),
    chats: (session, channelId) =>
      new Promise((resolve, reject) =>
        chatAsks.push({ session, channelId, resolve, reject }),
      ),
    source: (gatewayId, connect) => {
      sourceIds.push(gatewayId)
      const source = new FakeSource(connect)
      sources.push(source)
      return source
    },
  }
  const reached = reachedGateways(ports)
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0))
  return {
    reached,
    read,
    answers,
    chatAsks,
    sources,
    sourceIds,
    stop,
    settle,
    offer: (...keys: string[]) => {
      offered = keys.map((gatewayKey) => ({ gatewayKey, title: `${gatewayKey}'s Mac` }))
    },
    leaveUnread: (...homes: string[]) => {
      unread = homes
    },
    show: (key: string, view: ReachView<Session> | undefined) => changed?.(key, view),
    log,
    holdEnding: () => {
      let release = () => {}
      ending = new Promise((resolve) => {
        release = resolve
      })
      return release
    },
    replaceClients: (id: string) => {
      organizationId = id
    },
    link: (now: typeof link) => {
      link = now
    },
  }
}

describe("the window's reaches", () => {
  it("opens a guest-only source per offered gateway and tells it what a live session shares", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    expect(run.read).toEqual(["k"])
    expect(run.sourceIds).toEqual(run.reached.entries().map((each) => each.gatewayId))
    expect(run.reached.entries()).toMatchObject([
      {
        gatewayKey: "k",
        gatewayId: reachedGatewayId("k", 1),
        title: "k's Mac",
        live: false,
      },
    ])
    run.show("k", { shown: "live", session: { id: "s1" } })
    expect(run.reached.entries()[0]?.live).toBe(true)
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    expect(run.sources[0]?.told.at(-1)).toEqual([
      { conversationId: "c1", access: "comment", title: "Spacing tokens" },
    ])
  })

  it("asks a reached gateway the chats of each project it shares, and takes the newest settled", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    const project: Share = {
      ...chat,
      work: { kind: "project", id: "ch_aaaaaaaaaa" },
      title: "Design",
      lead: "lead",
    }
    run.answers[0]?.resolve({ shares: [project], nowMs: 1 })
    await run.settle()
    expect(run.chatAsks.map((ask) => ask.channelId)).toEqual(["ch_aaaaaaaaaa"])
    const row = { sessionId: "c9", title: "Tokens" } as SessionSummary
    run.chatAsks[0]?.resolve({ rows: [row], complete: true })
    await run.settle()
    const held = run.reached.reached().get("k")
    expect(held?.projects.get("ch_aaaaaaaaaa")?.read?.rows).toEqual([row])
    expect(run.sources[0]?.told.at(-1)).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ conversationId: "c9", access: "comment", row }),
      ]),
    )
  })

  it("says the chats are away while the gateway is, and connects only to a live session", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    const source = run.sources[0]
    const waiting = source?.connect()
    run.show("k", { shown: "live", session: { id: "s1" } })
    await expect(waiting).resolves.toEqual({ id: "s1", lent: true })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    run.show("k", { shown: "away" })
    expect(source?.told.at(-1)).toEqual([
      {
        conversationId: "c1",
        access: "comment",
        title: "Spacing tokens",
        away: "k's Mac",
      },
    ])
    await expect(source?.connect()).rejects.toThrow("away")
    run.show("k", { shown: "live", session: { id: "s2" } })
    expect(source?.told.at(-1)?.[0]?.away).toBeUndefined()
    await expect(source?.connect()).resolves.toEqual({ id: "s2", lent: true })
  })

  it("drops a gateway's chats when its reach ends, and its source when its offer goes", async () => {
    const run = setup()
    run.offer("k", "m")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    run.show("k", { shown: "ended" })
    expect(run.sources[0]?.told.at(-1)).toEqual([])
    expect(run.sources[0]?.disposed).toBe(false)
    await expect(run.sources[0]?.connect()).rejects.toThrow("ended")
    run.offer()
    run.reached.read()
    await run.settle()
    expect(run.sources[0]?.disposed).toBe(true)
    expect(run.sources[1]?.disposed).toBe(true)
    expect(run.reached.entries()).toEqual([])
  })

  it("[VISIT-017|test|unread-home-ends-nothing] keeps what an organization it could not read had offered", async () => {
    const run = setup()
    run.offer("k", "m")
    run.reached.read()
    await run.settle()
    run.offer("m")
    run.leaveUnread("home-k")
    run.reached.read()
    await run.settle()
    expect(run.read.at(-1)).toBe("m,k")
    expect([...run.reached.reached().keys()].sort()).toEqual(["k", "m"])
    run.leaveUnread("home-m")
    run.reached.read()
    await run.settle()
    expect([...run.reached.reached().keys()]).toEqual(["m"])
  })

  it("waits for the next session while the one it holds has closed, and makes one wait for every connect", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1", closed: true } })
    const source = run.sources[0]
    const first = source?.connect()
    const second = source?.connect()
    expect(first).toBe(second)
    run.show("k", { shown: "live", session: { id: "s2" } })
    await expect(first).resolves.toEqual({ id: "s2", lent: true })
  })

  it("takes no answer asked before the gateway was withdrawn and offered again", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.offer()
    run.reached.read()
    await run.settle()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s2" } })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    expect(run.reached.reached().get("k")?.chats).toEqual([])
  })

  it("reads a gateway again when one of its chats is refused", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    expect(run.answers).toHaveLength(1)
    for (const listener of run.sources[0]?.refused ?? []) listener("c1", new Error("no"))
    expect(run.answers).toHaveLength(2)
  })

  it("starts the reaches again over clients that replaced the ones they were started on", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.replaceClients("org#2")
    run.reached.read()
    await run.settle()
    expect(run.stop).toHaveBeenCalledTimes(1)
    expect(run.sources).toHaveLength(1)
    expect(run.sources[0]?.disposed).toBe(false)
    expect(run.reached.reached().get("k")).toMatchObject({
      shown: "opening",
      generation: 2,
      route: 1,
    })
    expect(run.reached.entries()[0]?.gatewayId).toBe(reachedGatewayId("k", 1))
    expect(run.sources[0]?.told.at(-1)).toEqual([
      {
        conversationId: "c1",
        access: "comment",
        title: "Spacing tokens",
        away: "k's Mac",
      },
    ])
    run.show("k", { shown: "live", session: { id: "s3" } })
    const stale = run.answers.at(-2)
    stale?.resolve({ shares: [], nowMs: 2 })
    await run.settle()
    expect(run.reached.reached().get("k")?.chats).toHaveLength(1)
  })

  it("keeps what it holds while the organization can't be reached, and lets go once unlinked", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    run.link("unreachable")
    run.reached.read()
    await run.settle()
    expect(run.stop).not.toHaveBeenCalled()
    expect(run.sources[0]?.disposed).toBe(false)
    expect(run.reached.reached().get("k")?.chats).toHaveLength(1)
    run.link("unlinked")
    run.reached.read()
    await run.settle()
    expect(run.stop).toHaveBeenCalledTimes(1)
    expect(run.sources[0]?.disposed).toBe(true)
    expect(run.reached.reached().size).toBe(0)
  })

  it("reads each live gateway as far as the person asked", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.reached.read(16)
    await run.settle()
    expect(run.answers.map((answer) => answer.pages)).toEqual([8, 16])
  })

  it("stops its reaches and holds nothing once stopped, and starts again on the next read", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    await run.reached.stop()
    expect(run.stop).toHaveBeenCalled()
    expect(run.sources[0]?.disposed).toBe(true)
    expect(run.reached.reached().size).toBe(0)
    run.reached.read()
    await run.settle()
    expect(run.log).toEqual(["start", "stop", "stopped", "start"])
    expect(run.reached.entries()).toMatchObject([{ gatewayId: reachedGatewayId("k", 2) }])
  })

  it("starts new reaches only once the ones before have hung up", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.settle()
    const release = run.holdEnding()
    run.replaceClients("org#2")
    run.reached.read()
    await run.settle()
    run.reached.read()
    await run.settle()
    expect(run.log).toEqual(["start", "stop"])
    release()
    await run.settle()
    await run.settle()
    expect(run.log).toEqual(["start", "stop", "stopped", "start"])
  })

  it("starts nothing for a read already under way when stopped", async () => {
    const run = setup()
    run.offer("k")
    run.reached.read()
    await run.reached.stop()
    await run.settle()
    expect(run.log).toEqual([])
    expect(run.reached.reached().size).toBe(0)
  })

  it("populates ownerName on reached guest chats only from org-qualified gateway.from candidates", async () => {
    const run = setup()
    run.offer("k", "Saurav's Mac")
    run.reached.read()
    await run.settle()
    run.show("k", { shown: "live", session: { id: "s1" } })
    run.answers[0]?.resolve({ shares: [chat], nowMs: 1 })
    await run.settle()
    expect(run.sources[0]?.told.at(-1)?.[0]?.ownerName).toBeUndefined()
    run.reached.setCandidates?.({
      people: [{ id: "saurav", name: "Local Saurav", you: true }],
      teams: [],
      complete: true,
    })
    expect(run.sources[0]?.told.at(-1)?.[0]?.ownerName).toBeUndefined()
    run.reached.setCandidates?.({
      people: [
        { id: "saurav", name: "Local Saurav", you: true },
        {
          id: "saurav",
          name: "Saurav",
          you: false,
          organization: { organizationId: "org", name: "Org" },
        },
      ],
      teams: [],
      complete: true,
    })
    expect(run.sources[0]?.told.at(-1)?.[0]?.ownerName).toBe("Saurav")
  })
})

it("names a gateway the same whichever route it has, and leaves other ids alone", () => {
  const names = [1, 12].map((route) => lastingGatewayId(reachedGatewayId("mac.3", route)))
  expect(names).toEqual(["guest:mac.3", "guest:mac.3"])
  expect(lastingGatewayId("gateway.7")).toBe("gateway.7")
})
