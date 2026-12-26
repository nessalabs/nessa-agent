import { describe, expect, it } from "vitest"
import {
  chatsMoved,
  conversationHeard,
  listAsked,
  listHeard,
  noChatRows,
  rowHeard,
  type ChatRows,
  type RowStep,
} from "./chat-rows"
import { chatRoutes, runsOn, type ChatPlace } from "./chat-place"
import { LOCAL_GATEWAY_ID, qualifyEntityId } from "./gateway-id"
import { emptyTranscript } from "./transcript"
import type { SessionSummary } from "./workspace-index"

const CHAT = "c1"
const BOX_GATEWAY = "gw-box"
const boxes = new Map([["box-1", BOX_GATEWAY]])
const works = ["here", "going", "there", "returning"] as const

const routesAt = (work: ChatPlace["work"]) =>
  chatRoutes(
    [{ sessionId: CHAT, work, boxId: "box-1", trouble: null, told: null }],
    boxes,
  )

const row = (gatewayId: string, id: string, revision: number): SessionSummary => ({
  id: qualifyEntityId(gatewayId, id),
  gatewayId,
  channelId: `${gatewayId} folder`,
  title: `${gatewayId} ${revision}`,
  model: { provider: "openai", modelId: "gpt-5.6-terra" },
  status: "idle",
  startedAt: 1,
  updatedAt: revision,
  preview: `${gatewayId} ${revision}`,
  pinned: false,
  unread: false,
  revision,
})

const steps = [
  "home speaks",
  "box speaks",
  "home repeats an old row",
  "list asked",
  "list answered",
  ...works,
  "home words",
  "box words",
] as const
type Step = (typeof steps)[number]

interface World {
  rows: ChatRows
  work: ChatPlace["work"]
  revisions: Record<string, number>
  words: Record<string, number>
  listing: { asked: number; sessions: readonly SessionSummary[] } | undefined
  shown: SessionSummary | undefined
  read: { revision: number; gatewayId?: string } | undefined
}

const start = (): World => ({
  rows: noChatRows,
  work: "here",
  revisions: { [LOCAL_GATEWAY_ID]: 5, [BOX_GATEWAY]: 1 },
  words: { [LOCAL_GATEWAY_ID]: 30, [BOX_GATEWAY]: 0 },
  listing: undefined,
  shown: undefined,
  read: undefined,
})

const chatIn = (world: World, gatewayId: string) =>
  row(gatewayId, CHAT, world.revisions[gatewayId] ?? 0)

function take(world: World, step: Step): void {
  const keep = <T>([rows, said]: RowStep<T>): T => {
    world.rows = rows
    return said
  }
  const show = (session: SessionSummary | undefined) => {
    if (!session) return
    expect(session.id).toBe(CHAT)
    if (session.revision > (world.shown?.revision ?? 0)) world.shown = session
  }
  const speak = (session: SessionSummary) => {
    const said = keep(
      rowHeard(world.rows, routesAt(world.work), { kind: "session", session }),
    )
    if (said?.kind === "session") show(said.session)
  }
  const say = (gatewayId: string) => {
    world.words[gatewayId] = (world.words[gatewayId] ?? 0) + 1
    const transcript = {
      ...emptyTranscript(CHAT),
      revision: world.words[gatewayId] ?? 0,
    }
    const heard = keep(
      conversationHeard(world.rows, routesAt(world.work), gatewayId, transcript),
    )
    const runsAt = runsOn(routesAt(world.work), CHAT).gatewayId
    expect(heard !== null).toBe(gatewayId === runsAt)
    if (!heard) return
    expect(heard.revision).toBeGreaterThan(world.read?.revision ?? 0)
    world.read = heard
  }
  switch (step) {
    case "home speaks":
    case "box speaks": {
      const gatewayId = step === "home speaks" ? LOCAL_GATEWAY_ID : BOX_GATEWAY
      world.revisions[gatewayId] = (world.revisions[gatewayId] ?? 0) + 1
      return speak(chatIn(world, gatewayId))
    }
    case "home repeats an old row":
      return speak(row(LOCAL_GATEWAY_ID, CHAT, 5))
    case "list asked":
      world.listing = {
        asked: keep(listAsked(world.rows)),
        sessions: [chatIn(world, LOCAL_GATEWAY_ID), chatIn(world, BOX_GATEWAY)],
      }
      return
    case "list answered": {
      if (!world.listing) return
      const listed = keep(
        listHeard(world.rows, routesAt(world.work), {
          ...world.listing,
          folded: new Set(),
          channels: new Map(),
        }),
      )
      world.listing = undefined
      expect(listed).toHaveLength(1)
      return show(listed[0])
    }
    case "home words":
      return say(LOCAL_GATEWAY_ID)
    case "box words":
      return say(BOX_GATEWAY)
    default: {
      const before = routesAt(world.work)
      world.work = step
      for (const session of keep(chatsMoved(world.rows, before, routesAt(step))))
        show(session)
    }
  }
}

function check(world: World): void {
  if (!world.shown) return
  const gatewayId = runsOn(routesAt(world.work), CHAT).gatewayId
  const home = world.rows.copies[CHAT]?.row
  const there = world.rows.copies[qualifyEntityId(BOX_GATEWAY, CHAT)]?.row
  const speaks = gatewayId === LOCAL_GATEWAY_ID ? home : (there ?? home)
  expect(world.shown).toMatchObject({
    gatewayId,
    title: home?.title,
    channelId: home?.channelId,
    preview: speaks?.preview,
  })
}

describe("CHATMOVE-009: one row and one conversation for a chat wherever it runs", () => {
  it("shows the newest word of both machines after every order of four steps", () => {
    const orders = (length: number): Step[][] =>
      length === 0
        ? [[]]
        : orders(length - 1).flatMap((order) => steps.map((step) => [...order, step]))
    for (const order of orders(4)) {
      const world = start()
      take(world, "list asked")
      take(world, "list answered")
      for (const step of order) {
        take(world, step)
        check(world)
      }
    }
  })

  it("shows the newest word of both machines through long random orders", () => {
    let seed = 7
    const random = (below: number) => {
      seed = (seed * 48_271) % 2_147_483_647
      return seed % below
    }
    for (let run = 0; run < 200; run += 1) {
      const world = start()
      for (let at = 0; at < 60; at += 1) {
        take(world, steps[random(steps.length)] ?? "here")
        check(world)
      }
    }
  })

  it("keeps the revisions of a chat that never moved", () => {
    const routes = routesAt("here")
    let rows = noChatRows
    for (const revision of [3, 4, 9]) {
      const session = row(LOCAL_GATEWAY_ID, "c2", revision)
      const [next, said] = rowHeard(rows, routes, { kind: "session", session })
      rows = next
      expect(said).toEqual({ kind: "session", session })
    }
    const [, gone] = rowHeard(rows, routes, {
      kind: "session-removed",
      sessionId: "c2",
      revision: 10,
    })
    expect(gone).toEqual({ kind: "session-removed", sessionId: "c2", revision: 10 })
  })

  it("lets a removal go that is older than the row it names", () => {
    const routes = routesAt("here")
    const session = row(LOCAL_GATEWAY_ID, "c2", 10)
    const [rows] = rowHeard(noChatRows, routes, { kind: "session", session })
    const removed = { kind: "session-removed", sessionId: "c2" } as const
    const [kept, late] = rowHeard(rows, routes, { ...removed, revision: 9 })
    expect(late).toBeNull()
    expect(kept.copies["c2"]?.row).toEqual(session)
    expect(rowHeard(kept, routes, { ...removed, revision: 10 })[1]).toEqual({
      ...removed,
      revision: 11,
    })
  })

  it("lets a list go that a later one overtook", () => {
    const routes = routesAt("here")
    const [first, early] = listAsked(noChatRows)
    const [second, late] = listAsked(first)
    const session = row(LOCAL_GATEWAY_ID, "c2", 1)
    const list = {
      sessions: [session],
      folded: new Set<string>(),
      channels: new Map<string, string>(),
    }
    const [rows] = listHeard(second, routes, { asked: late, ...list })
    const [, shown] = listHeard(rows, routes, { asked: early, ...list, sessions: [] })
    expect(shown).toEqual([session])
  })

  it("waits with a box's row until a list says what its folder is for", () => {
    const routes = chatRoutes([], boxes)
    const session = row(BOX_GATEWAY, CHAT, 4)
    const home = row(LOCAL_GATEWAY_ID, CHAT, 1)
    const heard = { kind: "session", session } as const
    const [asked, at] = listAsked(noChatRows)
    const list = {
      asked: at,
      folded: new Set<string>(),
      channels: new Map<string, string>(),
    }
    const [early, first] = rowHeard(asked, routes, heard)
    expect(first).toBeNull()
    const [unknown, shown] = listHeard(early, routes, { ...list, sessions: [home] })
    expect(shown).toEqual([home])
    expect(rowHeard(unknown, routes, heard)[1]).toBeNull()
    const channels = new Map([[session.channelId, undefined]])
    const [, moved] = chatsMoved(unknown, routes, routesAt("there"))
    expect(moved).toMatchObject([{ id: CHAT, gatewayId: BOX_GATEWAY }])
    const [again, next] = listAsked(unknown)
    const later = { asked: next, channels, sessions: [home, session] }
    const folder = new Map([[session.channelId, CHAT]])
    const before = {
      ...later,
      channels: folder,
      sessions: [home],
      folded: new Set<string>(),
    }
    const [ahead] = listHeard(again, routes, before)
    expect(rowHeard(ahead, routes, heard)[1]).toBeNull()
    const fork = row(BOX_GATEWAY, "c7", 1)
    expect(rowHeard(ahead, routes, { kind: "session", session: fork })[1]).toEqual({
      kind: "session",
      session: fork,
    })
    const copies = new Set([session.id])
    const [folded] = listHeard(again, routes, { ...later, folded: copies })
    expect(rowHeard(folded, routes, heard)[1]).toBeNull()
    const [own] = listHeard(again, routes, { ...later, folded: new Set() })
    expect(rowHeard(own, routes, heard)[1]).toEqual(heard)
  })

  it("hides a box's folder for a chat whose place isn't known yet", () => {
    const copy = row(BOX_GATEWAY, CHAT, 3)
    const home = row(LOCAL_GATEWAY_ID, CHAT, 1)
    const [asked, at] = listAsked(noChatRows)
    const [, shown] = listHeard(asked, chatRoutes([], boxes), {
      asked: at,
      sessions: [home, copy],
      folded: new Set([copy.id]),
      channels: new Map([[copy.channelId, CHAT]]),
    })
    expect(shown).toEqual([home])
  })
})
