import { describe, expect, it } from "vitest"
import {
  UNTITLED_GATEWAY,
  reachedUnread,
  reachedRestarted,
  reachedReading,
  offeredGateways,
  reachedAnswered,
  reachedProjectChats,
  reachedAway,
  reachedMore,
  reachedOffers,
  offersToReach,
  reachedShown,
  reachedWork,
  type Reached,
} from "./reached"
import type { Share, SharesRead } from "./shares"

const chat: Share = {
  work: { kind: "session", id: "c1" },
  subject: { kind: "person", id: "kai", organizationId: "acme" },
  access: "comment",
  ended: false,
  revision: 1,
  title: "Spacing tokens",
  owner: { kind: "person", id: "saurav" },
}

const read = (...shares: Share[]): SharesRead => ({ shares, nowMs: 1 })

function counter() {
  let count = 0
  return () => ++count
}

function liveWith(shares: SharesRead): Reached {
  const next = counter()
  const offered = reachedOffers(
    new Map(),
    [{ gatewayKey: "k", title: "Saurav's Mac" }],
    next,
  )
  return reachedAnswered(reachedShown(offered, "k", "live"), "k", 1, 1, shares)
}

describe("the gateways the window reaches", () => {
  it("names an untitled gateway by any offer's title, else as a teammate's gateway", () => {
    expect(
      offeredGateways("studio", [
        { gatewayKey: "k" },
        { gatewayKey: "k", title: "Saurav's Mac" },
        { gatewayKey: "j", title: "  " },
      ]),
    ).toEqual([
      { gatewayKey: "k", title: "Saurav's Mac" },
      { gatewayKey: "j", title: UNTITLED_GATEWAY },
    ])
  })

  it("names each offered gateway once, under its first title", () => {
    expect(
      offeredGateways("studio", [
        { gatewayKey: "k", title: "Saurav's Mac" },
        { gatewayKey: "k", title: "Other" },
        { gatewayKey: "m" },
      ]),
    ).toEqual([
      { gatewayKey: "k", title: "Saurav's Mac" },
      { gatewayKey: "m", title: UNTITLED_GATEWAY },
    ])
  })

  it("[VISIT-017|test|another-sign-in-starts-empty] holds nothing of a visit made through another sign-in", () => {
    const next = counter()
    const through = (home: string) => [{ gatewayKey: "x", title: "X", through: home }]
    const first = reachedOffers(new Map(), through("acme#1"), next)
    const shown = reachedShown(first, "x", "live")
    const held = reachedAnswered(shown, "x", 1, 1, read(chat))
    expect(held.get("x")?.chats).toHaveLength(1)
    expect(reachedOffers(held, through("acme#1"), next)).toBe(held)
    const swapped = reachedOffers(held, through("acme#2"), next).get("x")
    expect(swapped).toMatchObject({ through: "acme#2", shown: "opening", chats: [] })
    expect(swapped?.route).not.toBe(held.get("x")?.route)
  })

  it("[VISIT-017|test|stays-with-its-home] goes on through the home a visit has while that one offers it or is unread", () => {
    const by = (home: string) => ({ gatewayKey: "x", title: "X", through: home })
    const [acme, beta] = [by("acme#1"), by("beta#1")]
    const held = reachedOffers(new Map(), [beta], counter())
    const chosen = (reached: Reached, read: (typeof acme)[], unread: string[] = []) =>
      offersToReach(reached, read, unread).map((offer) => offer.through)
    expect(chosen(new Map(), [acme, beta])).toEqual(["acme#1"])
    expect(chosen(held, [acme, beta])).toEqual(["beta#1"])
    expect(chosen(held, [acme], ["beta#1"])).toEqual(["beta#1"])
    expect(chosen(held, [], ["beta#1"])).toEqual(["beta#1"])
    expect(chosen(held, [acme])).toEqual(["acme#1"])
    const ended = reachedShown(held, "x", "ended")
    expect(chosen(ended, [acme], ["beta#1"])).toEqual(["acme#1"])
    expect(chosen(ended, [], ["beta#1"])).toEqual([])
  })

  it("starts a new generation for a gateway offered again after it was withdrawn", () => {
    const next = counter()
    const first = reachedOffers(new Map(), [{ gatewayKey: "k", title: "Mac" }], next)
    expect(reachedOffers(first, [{ gatewayKey: "k", title: "Mac" }], next)).toBe(first)
    const gone = reachedOffers(first, [], next)
    expect(gone.size).toBe(0)
    const again = reachedOffers(gone, [{ gatewayKey: "k", title: "Mac" }], next)
    expect(again.get("k")?.generation).toBe(2)
  })

  it("takes a live gateway's read and the chats it reaches", () => {
    const held = liveWith(read(chat))
    expect(held.get("k")?.chats).toEqual([
      {
        conversationId: "c1",
        access: "comment",
        owner: { kind: "person", id: "saurav" },
        title: "Spacing tokens",
      },
    ])
    expect(reachedWork(held)).toEqual([
      { gatewayKey: "k", route: 1, title: "Saurav's Mac", away: false, share: chat },
    ])
  })

  it("keeps a gateway's route and chats when the reaches start again, and says it is away", () => {
    const offered = reachedOffers(
      new Map(),
      offeredGateways("studio", [{ gatewayKey: "k", title: "Saurav's Mac" }]),
      () => 1,
    )
    const read = reachedAnswered(reachedShown(offered, "k", "live"), "k", 1, 1, {
      shares: [chat],
      nowMs: 1,
    })
    const again = reachedRestarted(read, () => 2)
    expect(again.get("k")).toMatchObject({ generation: 2, route: 1, shown: "opening" })
    expect(again.get("k")?.chats).toHaveLength(1)
    expect(reachedAway(again.get("k")!)).toBe(true)
    const late = reachedAnswered(reachedShown(again, "k", "live"), "k", 1, 2, {
      shares: [],
      nowMs: 2,
    })
    expect(late.get("k")?.chats).toHaveLength(1)
  })

  it("stops reading once a gateway first shows more than opening", () => {
    const offered = reachedOffers(
      new Map(),
      offeredGateways("studio", [{ gatewayKey: "k", title: "Saurav's Mac" }]),
      () => 1,
    )
    const away = reachedShown(offered, "k", "away")
    expect(reachedReading(away)).toBe(false)
    expect(reachedReading(reachedShown(away, "k", "opening"))).toBe(false)
  })

  it("is still reading while a gateway held and not ended has not answered", () => {
    const offered = reachedOffers(
      new Map(),
      offeredGateways("studio", [
        { gatewayKey: "k", title: "Saurav's Mac", from: "saurav" },
      ]),
      () => 1,
    )
    expect(offered.get("k")?.from).toEqual({
      kind: "person",
      id: "saurav",
      organizationId: "studio",
    })
    expect(reachedReading(offered)).toBe(true)
    const live = reachedShown(offered, "k", "live")
    expect(reachedReading(live)).toBe(true)
    expect(reachedReading(reachedUnread(live, "k", 1))).toBe(false)
    expect(reachedUnread(live, "k", 2)).toBe(live)
    const back = reachedShown(
      reachedShown(reachedUnread(live, "k", 1), "k", "away"),
      "k",
      "live",
    )
    expect(reachedReading(back)).toBe(true)
    const read = reachedAnswered(live, "k", 1, 1, { shares: [chat], nowMs: 1 })
    expect(reachedReading(read)).toBe(false)
    expect(reachedReading(reachedShown(offered, "k", "ended"))).toBe(false)
    expect(reachedWork(read)[0]?.from).toEqual(offered.get("k")?.from)
  })

  it("drops an older read, one of another generation, and one taken while not live", () => {
    const held = liveWith(read(chat))
    expect(reachedAnswered(held, "k", 1, 1, read())).toBe(held)
    expect(reachedAnswered(held, "k", 2, 5, read())).toBe(held)
    const away = reachedShown(held, "k", "away")
    expect(reachedAnswered(away, "k", 1, 5, read())).toBe(away)
    expect(reachedAnswered(held, "k", 1, 2, read()).get("k")?.chats).toEqual([
      {
        conversationId: "c1",
        access: "ended",
        owner: { kind: "person", id: "saurav" },
        title: "Spacing tokens",
      },
    ])
  })

  it("keeps an away gateway's chats and says it is away until it is live again", () => {
    const away = reachedShown(liveWith(read(chat)), "k", "away")
    const gateway = away.get("k")
    expect(gateway && reachedAway(gateway)).toBe(true)
    expect(reachedWork(away)[0]?.away).toBe(true)
    const opening = reachedShown(away, "k", "opening").get("k")
    expect(opening && reachedAway(opening)).toBe(true)
    const back = reachedShown(away, "k", "live").get("k")
    expect(back && reachedAway(back)).toBe(false)
  })

  it("holds nothing for a gateway whose reach ended", () => {
    const ended = reachedShown(liveWith(read(chat)), "k", "ended")
    expect(ended.get("k")?.chats).toEqual([])
    expect(ended.get("k")?.read).toBeUndefined()
    expect(reachedWork(ended)).toEqual([])
  })

  it("says more is left while a gateway's newest read was cut short", () => {
    expect(reachedMore(liveWith(read(chat)))).toBe(false)
    expect(reachedMore(liveWith({ ...read(chat), more: true }))).toBe(true)
  })

  it("lists chats, projects and issues from a reached gateway", () => {
    const project: Share = { ...chat, work: { kind: "project", id: "p1" }, lead: "c9" }
    const issue: Share = { ...chat, work: { kind: "issue", id: "iss_1" } }
    expect(
      reachedWork(liveWith(read(chat, project, issue))).map((row) => row.share),
    ).toEqual([chat, project, issue])
  })

  it("takes a project's chats only in the reach they were asked in, and drops them with the share", () => {
    const project: Share = { ...chat, work: { kind: "project", id: "p1" }, lead: "c9" }
    const held = liveWith(read(project))
    const generation = held.get("k")?.generation ?? 0
    const rows = [{ sessionId: "c3", title: "Tokens" }]
    const stale = reachedProjectChats(held, "k", generation + 1, "p1", {
      seq: 1,
      answer: { rows, complete: true },
    })
    expect(stale).toBe(held)
    const taken = reachedProjectChats(held, "k", generation, "p1", {
      seq: 1,
      answer: { rows, complete: true },
    })
    expect(taken.get("k")?.chats.map((each) => each.conversationId)).toContain("c3")
    const unshared = reachedAnswered(taken, "k", generation, 99, read())
    expect(unshared.get("k")?.projects.size).toBe(0)
    expect(
      unshared.get("k")?.chats.find((each) => each.conversationId === "c3")?.access,
    ).toBe("ended")
  })
})
