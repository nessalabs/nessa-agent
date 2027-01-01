import { describe, expect, it } from "vitest"
import { qualifyEntityId } from "./gateway-id"
import {
  channelOnGateway,
  homeGateway,
  partsOf,
  joinProjects,
  rooted,
  rootsOf,
} from "./project-join"
import type { Channel, SessionSummary } from "./workspace-index"

const BOX = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40"
const BOX_GW = "gw-box"
const twinId = qualifyEntityId(BOX_GW, "ch_twin")

const channel = (over: Partial<Channel> & { id: string }): Channel => ({
  name: over.id,
  sectionId: "s",
  private: false,
  topic: "",
  ...over,
})

const session = (id: string, channelId: string, gatewayId?: string): SessionSummary =>
  ({
    id,
    channelId,
    gatewayId,
    title: id,
    model: { agent: "codex", model: "m" },
    status: "working",
    startedAt: 0,
    updatedAt: 0,
    preview: "",
    pinned: false,
    unread: false,
  }) as unknown as SessionSummary

const root = (homeBox: string | null, twins = [{ box: BOX, channel: "ch_twin" }]) =>
  channel({ id: "proj", gatewayId: "local", place: { revision: 1, homeBox, twins } })

const twin = channel({
  id: twinId,
  gatewayId: BOX_GW,
  twinOf: { gateway: "mac-identity", channel: "proj" },
})

const context = { localIdentity: "mac-identity", boxGateways: new Map([[BOX, BOX_GW]]) }

describe("one project wherever its sessions run", () => {
  it("hides the twin, lists its sessions under the root, and starts new ones on the box", () => {
    const joined = joinProjects(
      [root(BOX), twin],
      [session("a", "proj", "local"), session("b", twinId, BOX_GW)],
      context,
    )
    expect(joined.channels.map((each) => each.id)).toEqual(["proj"])
    expect(joined.sessions.map((each) => each.channelId)).toEqual(["proj", "proj"])
    expect(joined.sessions.map((each) => each.gatewayId)).toEqual(["local", BOX_GW])
    const project = joined.channels[0]!
    expect(project.places).toEqual({
      home: twinId,
      on: { local: "proj", [BOX_GW]: twinId },
    })
    expect(homeGateway(project)).toBe(BOX_GW)
    expect(channelOnGateway(project, "local")).toBe("proj")
    expect(channelOnGateway(project, BOX_GW)).toBe(twinId)
    expect(rooted(session("c", twinId, BOX_GW), joined.roots).channelId).toBe("proj")
  })

  it("starts on the Mac once the home is back, though the twin is kept", () => {
    const joined = joinProjects([root(null), twin], [], context)
    const project = joined.channels[0]!
    expect(homeGateway(project)).toBe("local")
    expect(channelOnGateway(project, BOX_GW)).toBe(twinId)
  })

  it("leaves the root home when the window has no entry for its box", () => {
    const joined = joinProjects([root(BOX)], [], {
      localIdentity: "mac-identity",
      boxGateways: new Map(),
    })
    expect(homeGateway(joined.channels[0]!)).toBe("local")
    expect(joined.channels[0]!.places?.on).toEqual({ local: "proj" })
  })

  it("keeps a twin of another Mac, or of a root this Mac does not have, as its own channel", () => {
    const other = channel({ ...twin, twinOf: { gateway: "other-mac", channel: "proj" } })
    expect(joinProjects([root(BOX), other], [], context).channels).toHaveLength(2)
    expect(joinProjects([twin], [], context).channels.map((each) => each.id)).toEqual([
      twinId,
    ])
    expect(
      joinProjects([root(BOX), twin], [], { ...context, localIdentity: undefined })
        .channels,
    ).toHaveLength(2)
  })

  it("[PROJWT-001|unit|every-computer] knows each computer its chats can be on, and its folder there", () => {
    const here = { ...root(BOX), folder: "/code/web" }
    const there = { ...twin, folder: "/work/web" }
    const old = {
      ...twin,
      id: qualifyEntityId(BOX_GW, "ch_old"),
      folder: "/work/web-old",
    }
    const [project] = joinProjects([here, there, old], [], context).channels
    expect(partsOf(project!)).toEqual([
      { gatewayId: "local", folder: "/code/web" },
      { gatewayId: BOX_GW, folder: "/work/web" },
    ])
    const named = {
      id: "proj",
      places: { home: "proj", on: { constructor: "x" }, folders: { [BOX_GW]: "/work" } },
    }
    expect(partsOf(named)).toEqual([{ gatewayId: "local" }, { gatewayId: "constructor" }])
    const moved = { id: "proj", chatFolders: [qualifyEntityId(BOX_GW, "ch_chat")] }
    expect(partsOf(moved)).toEqual([{ gatewayId: "local" }, { gatewayId: BOX_GW }])
  })

  it("starts a channel with no place on its own gateway", () => {
    const made = channel({ id: qualifyEntityId(BOX_GW, "ch_made"), gatewayId: BOX_GW })
    expect(homeGateway(made)).toBe(BOX_GW)
    expect(channelOnGateway(made, BOX_GW)).toBe(made.id)
    expect(channelOnGateway(made, "local")).toBeUndefined()
  })
})

describe("the project's coordinator chat follows the home until it begins", () => {
  const COORD = "5f0c2b8e-3a1d-4c7e-9b2f-6d4a8e1c0b73"
  const onBox = qualifyEntityId(BOX_GW, COORD)
  const withCoordinator = (homeBox: string | null) => ({
    ...root(homeBox),
    coordinatorConversationId: COORD,
  })
  const sharing = { ...twin, coordinatorConversationId: onBox }
  const coordinatorOf = (channels: Channel[], sessions: SessionSummary[] = []) =>
    joinProjects(channels, sessions, context).channels[0]?.coordinatorConversationId

  it("is the box's while the project runs there and it has begun nowhere", () => {
    expect(coordinatorOf([withCoordinator(BOX), sharing])).toBe(onBox)
    expect(coordinatorOf([withCoordinator(BOX)])).toBe(onBox)
  })

  it("is the Mac's while the project runs there", () => {
    expect(coordinatorOf([withCoordinator(null), sharing])).toBe(COORD)
  })

  it("stays where it began when the home moves", () => {
    expect(
      coordinatorOf([withCoordinator(BOX), sharing], [session(COORD, "proj", "local")]),
    ).toBe(COORD)
    expect(
      coordinatorOf([withCoordinator(null), sharing], [session(onBox, twinId, BOX_GW)]),
    ).toBe(onBox)
  })

  it("shows the Mac's when both began, so every surface shows the same one", () => {
    expect(
      coordinatorOf(
        [withCoordinator(BOX), sharing],
        [session(onBox, twinId, BOX_GW), session(COORD, "proj", "local")],
      ),
    ).toBe(COORD)
  })
})

describe("CHATMOVE-009: the folder a box keeps for one chat", () => {
  const chatFolder = channel({
    id: qualifyEntityId(BOX_GW, "ch_chat"),
    gatewayId: BOX_GW,
    twinOf: { gateway: "mac-identity", channel: "proj", chat: "a" },
  })
  const copyId = qualifyEntityId(BOX_GW, "a")

  it("is no project of its own, and never where new chats start", () => {
    const joined = joinProjects(
      [root(null, []), chatFolder],
      [
        session("a", "proj", "local"),
        session(copyId, chatFolder.id, BOX_GW),
        session(qualifyEntityId(BOX_GW, "b"), chatFolder.id, BOX_GW),
      ],
      context,
    )
    expect(joined.channels.map((each) => each.id)).toEqual(["proj"])
    expect(joined.channels[0]?.places?.on).toEqual({ local: "proj" })
    expect(joined.sessions.map((each) => each.channelId)).toEqual([
      "proj",
      "proj",
      "proj",
    ])
    expect([...joined.copies]).toEqual([copyId])
    expect(rootsOf(joined.channels).get(chatFolder.id)).toBe("proj")
  })

  it("is no project either when its own project is gone or this computer isn't known yet", () => {
    const twinOf = { gateway: "mac-identity", channel: "deleted", chat: "a" }
    const gone = { ...chatFolder, twinOf }
    expect(joinProjects([gone], [], context).channels).toEqual([])
    const unknown = { ...context, localIdentity: undefined }
    expect(joinProjects([chatFolder], [], unknown).channels).toEqual([])
  })

  it("is a project like any other on another computer", () => {
    const other = { ...context, localIdentity: "another-mac" }
    expect(joinProjects([chatFolder], [], other).channels).toHaveLength(1)
  })

  it("leaves the project's own copy on that box as it was", () => {
    const joined = joinProjects([root(BOX), twin, chatFolder], [], context)
    expect(joined.channels[0]?.places?.on).toEqual({ local: "proj", [BOX_GW]: twinId })
  })
})
