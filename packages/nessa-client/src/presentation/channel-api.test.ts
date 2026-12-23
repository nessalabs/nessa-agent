import { describe, expect, it, vi } from "vitest"
import { longestWait } from "../domain/method-waits.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import type { Channel } from "../generated/product.js"
import { channelRefusal, createChannelApi } from "./channel-api.js"

const made: Channel = {
  channelId: "ch_abcdefgh27",
  name: "design-review",
  folder: "/Users/me/.nessa/channels/ch_abcdefgh27",
  folderMade: true,
  agent: "codex",
  model: "gpt-5.6-terra",
  approvalMode: "auto",
  notes: "",
  coordinatorConversationId: null,
  coordinatorOn: false,
  createdAtMs: 1000,
  place: { version: 0, homeBox: null, twins: [] },
  twinOf: null,
  owner: { kind: "person", id: "person-1" },
}

const BOX = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40"
const LATER_BOX = "7a1e4c2d-9b3f-4e8a-b6c5-1d2f3a4b5c60"

const conversations: Channel = {
  channelId: "default",
  name: "Conversations",
  folder: "/Users/me/.nessa/workspaces/default",
  folderMade: false,
  agent: null,
  model: null,
  approvalMode: "ask",
  notes: "",
  coordinatorConversationId: null,
  coordinatorOn: false,
  createdAtMs: 0,
  place: { version: 0, homeBox: null, twins: [] },
  twinOf: null,
  owner: { kind: "person", id: "person-1" },
}

describe("the person's channels", () => {
  it("makes a channel and lists them, the default first", async () => {
    const request = vi
      .fn()
      .mockResolvedValueOnce({ channel: made })
      .mockResolvedValueOnce({ channels: [conversations, made], complete: true })
    const api = createChannelApi({ request })
    const params = {
      requestId: "r1",
      name: "design-review",
      agent: "codex",
      model: "gpt-5.6-terra",
      approvalMode: "auto" as const,
      resources: ["/Users/me/brand-kit"],
    }
    expect(await api.create(params)).toEqual(made)
    expect(request).toHaveBeenCalledWith("channel.create", params, {
      atLeastMs: longestWait("channel.create", {}),
    })
    expect(await api.list()).toEqual({ channels: [conversations, made], complete: true })
    expect(request).toHaveBeenLastCalledWith("channel.list", {})
  })

  it("makes a channel that takes its issues from GitHub", async () => {
    const issues = {
      kind: "github",
      repository: "nessalabs/nessa-agent",
      repositoryId: 9001,
      state: "armed",
    }
    const api = createChannelApi({
      request: vi.fn().mockResolvedValue({ channel: made, issues }),
    })
    expect(
      await api.create({
        requestId: "r2",
        name: "agent",
        agent: "codex",
        model: "m",
        issues: { kind: "github", repository: "nessalabs/nessa-agent" },
      }),
    ).toEqual(made)
  })

  it("refuses an answer that is not the protocol's", async () => {
    for (const answer of [
      null,
      { channel: { ...made, channelId: "ch_bad" } },
      { channel: { ...made, approvalMode: "never" } },
      { channel: { ...made, resources: ["/listed"] } },
      { channel: { ...made, createdAtMs: -1 } },
      // A channel names no computer: its agents run on the gateway (ADR 1417).
      { channel: { ...made, threadPlacement: "local" } },
      { channel: { ...made, coordinatorPlacement: "local" } },
    ]) {
      const api = createChannelApi({ request: vi.fn().mockResolvedValue(answer) })
      await expect(
        api.create({ requestId: "r", name: "x", agent: "codex", model: "m" }),
      ).rejects.toThrow(/Invalid channel/)
    }
    const api = createChannelApi({
      request: vi.fn().mockResolvedValue({ channels: [made] }),
    })
    await expect(api.list()).rejects.toThrow(/Invalid channel/)
  })

  it("reads every page of a list the gateway cut, and refuses a cursor that goes nowhere", async () => {
    const later = { ...made, channelId: "ch_bbbbbbbbbb", name: "later" }
    const request = vi
      .fn()
      .mockResolvedValueOnce({
        channels: [conversations, made],
        complete: false,
        cursor: made.channelId,
      })
      .mockResolvedValueOnce({ channels: [later], complete: true })
    const api = createChannelApi({ request })
    expect(await api.list()).toEqual({
      channels: [conversations, made, later],
      complete: true,
    })
    expect(request).toHaveBeenNthCalledWith(1, "channel.list", {})
    expect(request).toHaveBeenNthCalledWith(2, "channel.list", { after: made.channelId })
    for (const pages of [
      // The same cursor again would never end.
      [
        { channels: [made], complete: false, cursor: made.channelId },
        { channels: [], complete: false, cursor: made.channelId },
      ],
      // A cut page with no cursor, a whole one with one, and a default cursor.
      [{ channels: [made], complete: false }],
      [{ channels: [made], complete: true, cursor: made.channelId }],
      [{ channels: [conversations], complete: false, cursor: "default" }],
    ]) {
      const answers = vi.fn()
      for (const page of pages) answers.mockResolvedValueOnce(page)
      await expect(createChannelApi({ request: answers }).list()).rejects.toThrow(
        /Invalid channel/,
      )
    }
  })

  it("moves where a channel's new sessions start and reads its place back", async () => {
    const homed: Channel = {
      ...conversations,
      place: {
        version: 1,
        homeBox: BOX,
        twins: [{ box: BOX, channel: "ch_twintwin22" }],
      },
    }
    const request = vi.fn().mockResolvedValue({ channel: homed })
    const api = createChannelApi({ request })
    const params = {
      requestId: "h1",
      channelId: "default",
      expectedVersion: 0,
      home: { box: BOX, channel: "ch_twintwin22" },
    }
    expect(await api.setHome(params)).toEqual(homed)
    expect(request).toHaveBeenCalledWith("channel.setHome", params)
    expect(channelRefusal(new NessaRpcError("place_changed", "x"))).toBe("place_changed")
    expect(channelRefusal(new NessaRpcError("box_not_found", "x"))).toBe("box_not_found")
  })

  it("makes a twin naming its root, and reads the root back", async () => {
    const twin: Channel = {
      ...made,
      twinOf: { gateway: "gw_mac", channel: "default" },
    }
    const request = vi.fn().mockResolvedValue({ channel: twin })
    const api = createChannelApi({ request })
    const params = {
      requestId: "home-gw_mac-default",
      name: "Conversations",
      agent: "codex",
      model: "m",
      twinOf: { gateway: "gw_mac", channel: "default" },
    }
    expect(await api.create(params)).toEqual(twin)
    expect(request).toHaveBeenCalledWith("channel.create", params, {
      atLeastMs: longestWait("channel.create", {}),
    })
  })

  it("refuses a place or a root that is not the protocol's", async () => {
    const twins = (...boxes: string[]) =>
      boxes.map((box) => ({ box, channel: "ch_twintwin22" }))
    for (const value of [
      { ...made, place: undefined },
      { ...made, twinOf: undefined },
      { ...made, place: { version: -1, homeBox: null, twins: [] } },
      { ...made, place: { version: 0, homeBox: null, twins: [], extra: 1 } },
      { ...made, place: { version: 1, homeBox: BOX, twins: [] } },
      { ...made, place: { version: 1, homeBox: BOX.toUpperCase(), twins: [] } },
      { ...made, place: { version: 1, homeBox: null, twins: twins(LATER_BOX, BOX) } },
      { ...made, place: { version: 1, homeBox: null, twins: twins(BOX, BOX) } },
      {
        ...made,
        place: { version: 1, homeBox: null, twins: [{ box: BOX, channel: "default" }] },
      },
      { ...made, twinOf: { gateway: "", channel: "default" } },
      { ...made, twinOf: { gateway: "g".repeat(201), channel: "default" } },
      { ...made, twinOf: { gateway: "g", channel: "nope" } },
    ]) {
      const api = createChannelApi({
        request: vi.fn().mockResolvedValue({ channel: value }),
      })
      await expect(
        api.setHome({
          requestId: "r",
          channelId: "default",
          expectedVersion: 0,
          home: null,
        }),
      ).rejects.toThrow(/Invalid channel/)
    }
    const ordered = {
      ...made,
      place: { version: 2, homeBox: LATER_BOX, twins: twins(BOX, LATER_BOX) },
    }
    const api = createChannelApi({
      request: vi.fn().mockResolvedValue({ channel: ordered }),
    })
    expect(
      await api.setHome({
        requestId: "r",
        channelId: "default",
        expectedVersion: 1,
        home: null,
      }),
    ).toEqual(ordered)
  })

  it("shares the root's coordinator with its twin", async () => {
    const coordinator = "5f0c1d2e-3a4b-4c5d-8e6f-7a8b9c0d1e2f"
    const twin: Channel = {
      ...made,
      twinOf: { gateway: "gw_mac", channel: "default", coordinator },
    }
    const api = createChannelApi({
      request: vi.fn().mockResolvedValue({ channel: twin }),
    })
    expect(
      await api.create({ requestId: "r", name: "n", agent: "codex", model: "m" }),
    ).toEqual(twin)
    const wrong = createChannelApi({
      request: vi.fn().mockResolvedValue({
        channel: { ...twin, twinOf: { ...twin.twinOf, coordinator: "nope" } },
      }),
    })
    await expect(
      wrong.create({ requestId: "r", name: "n", agent: "codex", model: "m" }),
    ).rejects.toThrow(/Invalid channel/)
  })

  it("copies a folder in pieces: packs it, reads it, and seeds the twin", async () => {
    const digest = `sha256:${"a".repeat(64)}`
    const request = vi
      .fn()
      .mockResolvedValueOnce({ pack: { size: 3, digest, history: true } })
      .mockResolvedValueOnce({ data: "AQID" })
      .mockResolvedValueOnce({ received: 3, seeded: true })
    const api = createChannelApi({ request })
    expect(await api.folderPack({ requestId: "r", channelId: "default" })).toEqual({
      size: 3,
      digest,
      history: true,
    })
    const piece = await api.folderRead({ channelId: "default", digest, offset: 0 })
    expect([...piece]).toEqual([1, 2, 3])
    expect(
      await api.folderSeed({
        requestId: "s",
        channelId: "ch_abcdefgh27",
        digest,
        size: 3,
        offset: 0,
        data: piece,
      }),
    ).toEqual({ received: 3, seeded: true })
    expect(request).toHaveBeenLastCalledWith(
      "channel.folderSeed",
      {
        requestId: "s",
        channelId: "ch_abcdefgh27",
        digest,
        size: 3,
        offset: 0,
        data: "AQID",
      },
      { atLeastMs: longestWait("channel.folderSeed", {}) },
    )
  })

  it("reads a channel's icon, or null when it has none", async () => {
    const icon = { mediaType: "image/png", data: "AQID" }
    const request = vi
      .fn()
      .mockResolvedValueOnce({ icon })
      .mockResolvedValueOnce({ icon: null })
    const api = createChannelApi({ request })
    expect(await api.icon({ channelId: "ch_abcdefgh27" })).toEqual(icon)
    expect(request).toHaveBeenLastCalledWith("channel.icon", {
      channelId: "ch_abcdefgh27",
    })
    expect(await api.icon({ channelId: "default" })).toBeNull()
  })

  it("refuses a copy answer that is not the protocol's", async () => {
    const digest = `sha256:${"a".repeat(64)}`
    for (const pack of [
      { size: 0, digest, history: false },
      { size: 3, digest: "sha256:XYZ", history: false },
      { size: 3, digest, history: "yes" },
      { size: 3, digest },
    ]) {
      const api = createChannelApi({ request: vi.fn().mockResolvedValue({ pack }) })
      await expect(
        api.folderPack({ requestId: "r", channelId: "default" }),
      ).rejects.toThrow(/Invalid channel/)
    }
    for (const data of ["AQI", "AQID=", 3]) {
      const api = createChannelApi({ request: vi.fn().mockResolvedValue({ data }) })
      await expect(
        api.folderRead({ channelId: "default", digest, offset: 0 }),
      ).rejects.toThrow(/Invalid channel/)
    }
    const past = createChannelApi({
      request: vi.fn().mockResolvedValue({ received: 4, seeded: false }),
    })
    await expect(
      past.folderSeed({
        requestId: "s",
        channelId: "ch_abcdefgh27",
        digest,
        size: 3,
        offset: 0,
        data: new Uint8Array(),
      }),
    ).rejects.toThrow(/Invalid channel/)
  })

  it("reads a refusal's code when this build knows it", () => {
    expect(channelRefusal(new NessaRpcError("channel_folder_refused", "refused"))).toBe(
      "channel_folder_refused",
    )
    expect(channelRefusal(new NessaRpcError("something_else", "x"))).toBeUndefined()
    expect(channelRefusal(new Error("x"))).toBeUndefined()
  })
})
