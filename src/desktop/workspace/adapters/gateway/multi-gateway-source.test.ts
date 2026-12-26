import { describe, expect, it, vi } from "vitest"
import {
  LOCAL_GATEWAY_ID,
  qualifyEntityId,
  type GatewayConnectionState,
} from "../../model/gateway-id"
import {
  WorkspaceSourceError,
  type WorkspaceSource,
  type WorkspaceUpdate,
} from "../../application/ports"
import type { ChatPlaces } from "../../application/ports"
import type { ChatPlace } from "../../model/chat-place"
import type { Transcript } from "../../model/transcript"
import type { SessionSummary, WorkspaceIndex } from "../../model/workspace-index"
import {
  multiGatewaySource,
  type ManagedWorkspaceGateway,
  type MultiGatewayWorkspaceBacking,
} from "./multi-gateway-source"

function fakeWorkspaceSource(
  name: string,
  options: { failIndex?: boolean } = {},
): {
  source: WorkspaceSource
  emit: (update: WorkspaceUpdate) => void
  sent: Array<{ sessionId: string; channelId?: string; text: string }>
} {
  const listeners = new Set<(u: WorkspaceUpdate) => void>()
  const sent: Array<{ sessionId: string; channelId?: string; text: string }> = []
  const session: SessionSummary = {
    id: "sess-1",
    channelId: "default",
    title: `${name} chat`,
    model: { provider: "anthropic", modelId: "claude-sonnet-4-5" },
    status: "idle",
    startedAt: 1,
    updatedAt: 2,
    preview: "hello",
    pinned: false,
    unread: false,
    revision: 1,
  }
  const indexData: WorkspaceIndex = {
    sections: [{ id: "gateway", name: "Nessa" }],
    channels: [
      {
        id: "default",
        name: "general",
        sectionId: "gateway",
        private: false,
        topic: "",
        coordinatorConversationId: "coord-1",
      },
    ],
    sessions: [session],
  }
  const transcriptData: Transcript = {
    sessionId: "sess-1",
    messages: [],
    revision: 1,
  } as unknown as Transcript

  const source: WorkspaceSource = {
    index: vi.fn(async () => {
      if (options.failIndex) throw new WorkspaceSourceError("unavailable")
      return indexData
    }),
    transcript: vi.fn(async (id: string) => ({ ...transcriptData, sessionId: id })),
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    send: vi.fn(async (msg) => {
      sent.push({
        sessionId: msg.sessionId,
        channelId: msg.start?.channelId,
        text: msg.text,
      })
    }),
    approve: vi.fn(async () => {}),
    deny: vi.fn(async () => {}),
    answerQuestion: vi.fn(async () => {}),
    stop: vi.fn(async () => {}),
    setModel: vi.fn(async () => ({ applied: true }) as never),
    setAccess: vi.fn(async () => {}),
    setUsageLimitAutoContinue: vi.fn(async () => {}),
    setPinned: vi.fn(async () => {}),
    archive: vi.fn(async () => {}),
    rename: vi.fn(async () => {}),
    fork: vi.fn(async (id: string) => `${id}-fork`),
    delete: vi.fn(async () => {}),
    markRead: vi.fn(async () => {}),
    keepFollowing: vi.fn(),
  }

  return {
    source,
    emit: (u) => {
      for (const l of listeners) l(u)
    },
    sent,
  }
}

function makeBacking(initial: ManagedWorkspaceGateway[]): {
  backing: MultiGatewayWorkspaceBacking
  setEntries: (next: ManagedWorkspaceGateway[]) => void
} {
  let current = initial
  const listeners = new Set<() => void>()
  return {
    backing: {
      entries: () => current,
      entry: (id) => current.find((g) => g.gatewayId === id),
      onTopologyChange: (l) => {
        listeners.add(l)
        return () => listeners.delete(l)
      },
    },
    setEntries: (next) => {
      current = next
      for (const l of listeners) l()
    },
  }
}

describe("multiGatewaySource (ADR 1417 G1, G2, G6, G9, G10, G11)", () => {
  it("qualifies identical raw IDs across gateways without colliding (G10)", async () => {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud")
    const { backing } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloud.source,
      },
    ])
    const composite = multiGatewaySource(backing)
    const idx = await composite.index()

    expect(idx.sections.map((s) => s.name)).toEqual(["This Mac", "Cloud Box"])
    expect(idx.channels).toHaveLength(2)
    expect(idx.channels[0].id).toBe("default")
    expect(idx.channels[1].id).toBe(qualifyEntityId("cloud-1", "default"))
    expect(idx.sessions).toHaveLength(2)
    expect(idx.sessions[0].id).toBe("sess-1")
    expect(idx.sessions[1].id).toBe(qualifyEntityId("cloud-1", "sess-1"))
  })

  it("never lists a guest-only gateway, and routes its chats to it", async () => {
    const local = fakeWorkspaceSource("Local")
    const guest = fakeWorkspaceSource("Guest")
    const { backing } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "guest:k",
        label: "Saurav's Mac",
        status: "connected",
        workspace: guest.source,
        listed: false,
      },
    ])
    const composite = multiGatewaySource(backing)
    const idx = await composite.index()
    expect(guest.source.index).not.toHaveBeenCalled()
    expect(idx.sections.map((s) => s.name)).toEqual(["Nessa"])
    const read = await composite.transcript(qualifyEntityId("guest:k", "c1"))
    expect(guest.source.transcript).toHaveBeenCalledWith("c1", undefined)
    await composite.transcript(qualifyEntityId("guest:k", "c1"), "fresh")
    expect(guest.source.transcript).toHaveBeenLastCalledWith("c1", "fresh")
    expect(read.sessionId).toBe(qualifyEntityId("guest:k", "c1"))
  })

  it("isolates gateway B failure while gateway A stays live (G1)", async () => {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud", { failIndex: true })
    const { backing } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloud.source,
      },
    ])
    const composite = multiGatewaySource(backing)
    const idx = await composite.index()

    expect(idx.sections.map((s) => s.name)).toEqual(["This Mac", "Cloud Box"])
    expect(idx.channels.map((c) => c.id)).toEqual(["default"])
    expect(idx.sessions.map((s) => s.id)).toEqual(["sess-1"])
  })

  it("never falls back to gateway A when sending to an offline or auth-refused gateway B (G2, G9)", async () => {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud")
    const makeEntry = (status: GatewayConnectionState): ManagedWorkspaceGateway[] => [
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      { gatewayId: "cloud-1", label: "Cloud Box", status, workspace: cloud.source },
    ]
    const { backing, setEntries } = makeBacking(makeEntry("disconnected"))
    const composite = multiGatewaySource(backing)
    const remoteSessionId = qualifyEntityId("cloud-1", "sess-1")

    await expect(
      composite.send({
        sessionId: remoteSessionId,
        initiator: "person",
        messageId: "m1",
        expectedAskId: "ask",
        text: "hi",
        model: { provider: "anthropic", modelId: "claude-sonnet-4-5" },
      }),
    ).rejects.toMatchObject({ reason: "unavailable", uncertain: false })
    expect(local.sent).toHaveLength(0)
    expect(cloud.sent).toHaveLength(0)

    setEntries(makeEntry("auth-refused"))
    await expect(composite.transcript(remoteSessionId)).rejects.toMatchObject({
      reason: "signed-out",
    })
    expect(local.sent).toHaveLength(0)
  })

  it("[MODEL-080|test|answer-admission-unknown] keeps the answer unsent when the remote cannot wake", async () => {
    const cloud = fakeWorkspaceSource("Cloud")
    const { backing } = makeBacking([
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        boxId: "box",
        status: "disconnected",
        workspace: cloud.source,
      },
    ])
    const wake = vi.fn(async () => {
      throw new Error("offline")
    })
    const source = multiGatewaySource({ ...backing, wake })
    await expect(
      source.send({
        sessionId: qualifyEntityId("cloud-1", "sess-1"),
        initiator: "person",
        messageId: "m1",
        expectedAskId: "ask",
        text: "hi",
        model: { provider: "anthropic", modelId: "claude-sonnet-4-5" },
      }),
    ).rejects.toMatchObject({ reason: "unavailable", uncertain: false })
    expect(wake).toHaveBeenCalledExactlyOnceWith("cloud-1")
    expect(cloud.sent).toHaveLength(0)
  })

  it("routes remote sends and forks to the owning gateway and emits resync on topology change (G6, G11)", async () => {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud")
    const { backing, setEntries } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloud.source,
      },
    ])
    const composite = multiGatewaySource(backing)
    const updates: WorkspaceUpdate[] = []
    const unsub = composite.subscribe((u) => updates.push(u))

    await composite.send({
      sessionId: "new-draft-uuid",
      initiator: "person",
      messageId: "m2",
      text: "run tests",
      model: { provider: "anthropic", modelId: "claude-sonnet-4-5" },
      start: { channelId: qualifyEntityId("cloud-1", "default"), title: "New" },
    })
    expect(cloud.sent).toEqual([
      { sessionId: "new-draft-uuid", channelId: "default", text: "run tests" },
    ])
    expect(local.sent).toHaveLength(0)

    const forked = await composite.fork(qualifyEntityId("cloud-1", "sess-1"), "person")
    expect(forked).toBe(qualifyEntityId("cloud-1", "sess-1-fork"))

    // Removing cloud-1 emits resync and stops forwarding its updates (G11).
    setEntries([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
    ])
    expect(updates.some((u) => u.kind === "resync")).toBe(true)
    const countBefore = updates.length
    cloud.emit({ kind: "session-removed", sessionId: "sess-1", revision: 2 })
    expect(updates.length).toBe(countBefore)
    unsub()
  })

  it("re-subscribes when a re-paired gateway replaces its WorkspaceSource under the same gatewayId (B2, G7)", () => {
    const local = fakeWorkspaceSource("Local")
    const cloudV1 = fakeWorkspaceSource("Cloud v1")
    const cloudV2 = fakeWorkspaceSource("Cloud v2")
    const { backing, setEntries } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloudV1.source,
      },
    ])
    const composite = multiGatewaySource(backing)
    const updates: WorkspaceUpdate[] = []
    const unsub = composite.subscribe((u) => updates.push(u))

    // Replace cloud-1's source (re-pair).
    setEntries([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloudV2.source,
      },
    ])
    const afterSwap = updates.length
    cloudV1.emit({ kind: "session-removed", sessionId: "old", revision: 1 })
    expect(updates.length).toBe(afterSwap)

    cloudV2.emit({ kind: "session-removed", sessionId: "fresh", revision: 2 })
    expect(updates[updates.length - 1]).toEqual({
      kind: "session-removed",
      sessionId: qualifyEntityId("cloud-1", "fresh"),
      revision: 2,
    })
    unsub()
  })

  it("preserves last known remote channels and sessions during transient reconnects, and drops them on removal", async () => {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud")
    const { backing, setEntries } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloud.source,
      },
    ])
    const composite = multiGatewaySource(backing)

    // First load populates cache for cloud-1.
    const initial = await composite.index()
    expect(initial.sessions.map((s) => s.id)).toEqual([
      "sess-1",
      qualifyEntityId("cloud-1", "sess-1"),
    ])

    // Transient reconnecting state preserves cloud-1's channels and sessions.
    setEntries([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        label: "Cloud Box",
        status: "reconnecting",
        workspace: cloud.source,
      },
    ])
    const duringReconnect = await composite.index()
    expect(duringReconnect.sessions.map((s) => s.id)).toEqual([
      "sess-1",
      qualifyEntityId("cloud-1", "sess-1"),
    ])

    // Explicit removal evicts cloud-1 from the index.
    setEntries([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
    ])
    const afterRemove = await composite.index()
    expect(afterRemove.sessions.map((s) => s.id)).toEqual(["sess-1"])
  })
})

describe("CHATMOVE-009: one row for a chat that moved to a box", () => {
  const MOVED = qualifyEntityId("cloud-1", "sess-1")
  const at = (work: ChatPlace["work"]): ChatPlace => ({
    sessionId: "sess-1",
    work,
    boxId: work === "here" ? null : "box-1",
    trouble: null,
    told: null,
  })

  function setUp(work: ChatPlace["work"]) {
    const local = fakeWorkspaceSource("Local")
    const cloud = fakeWorkspaceSource("Cloud")
    let places: readonly ChatPlace[] = [at(work)]
    const listeners = new Set<(places: readonly ChatPlace[]) => void>()
    const chatPlaces: ChatPlaces = {
      current: () => places,
      read: vi.fn(async () => places),
      subscribe: (listener) => {
        listeners.add(listener)
        return () => listeners.delete(listener)
      },
      move: vi.fn(async () => null),
    }
    const { backing } = makeBacking([
      {
        gatewayId: LOCAL_GATEWAY_ID,
        label: "This Mac",
        status: "connected",
        workspace: local.source,
      },
      {
        gatewayId: "cloud-1",
        boxId: "box-1",
        label: "Cloud Box",
        status: "connected",
        workspace: cloud.source,
      },
    ])
    const source = multiGatewaySource(backing, chatPlaces)
    const heard: WorkspaceUpdate[] = []
    source.subscribe((update) => heard.push(update))
    const go = (next: ChatPlace["work"]) => {
      places = [at(next)]
      for (const listener of listeners) listener(places)
    }
    return { local, cloud, source, heard, go, chatPlaces }
  }

  it("lists it once, in its own project and under its own name", async () => {
    const { source } = setUp("there")
    const index = await source.index()
    expect(index.sessions).toMatchObject([
      { id: MOVED, channelId: "default", title: "Local chat", gatewayId: "cloud-1" },
    ])
    expect(index.listedAs).toEqual({ "sess-1": MOVED })
    expect(index.chatPlaces).toEqual([at("there")])
  })

  it("reads and sends where it works, and names, pins and deletes it at home", async () => {
    const { source, local, cloud } = setUp("there")
    await source.index()
    await source.transcript(MOVED)
    await source.rename(MOVED, "Better", "person")
    await source.setPinned(MOVED, true, "person")
    await source.archive(MOVED, "person")
    await source.delete(MOVED, "person")
    expect(cloud.source.transcript).toHaveBeenCalledWith("sess-1", undefined)
    expect(local.source.rename).toHaveBeenCalledWith("sess-1", "Better", "person")
    expect(local.source.setPinned).toHaveBeenCalledWith("sess-1", true, "person")
    expect(local.source.archive).toHaveBeenCalledWith("sess-1", "person")
    expect(local.source.delete).toHaveBeenCalledWith("sess-1", "person")
    expect(cloud.source.delete).not.toHaveBeenCalled()
  })

  it("hears both sides as one chat, and only home removes it", async () => {
    const { source, local, cloud, heard } = setUp("there")
    const { sessions } = await source.index()
    heard.length = 0
    const raw = { ...sessions[0]!, id: "sess-1", gatewayId: undefined }
    cloud.emit({
      kind: "session",
      session: { ...raw, title: "Box name", preview: "working", revision: 2 },
    })
    local.emit({ kind: "session", session: { ...raw, title: "Renamed", revision: 2 } })
    expect(heard).toMatchObject([
      { session: { id: MOVED, title: "Local chat", preview: "working", revision: 3 } },
      { session: { id: MOVED, title: "Renamed", preview: "working", revision: 4 } },
    ])
    heard.length = 0
    cloud.emit({ kind: "session-removed", sessionId: "sess-1", revision: 3 })
    expect(heard).toEqual([])
    local.emit({ kind: "session-removed", sessionId: "sess-1", revision: 3 })
    expect(heard).toEqual([{ kind: "session-removed", sessionId: MOVED, revision: 5 }])
    heard.length = 0
    cloud.emit({ kind: "session", session: { ...raw, revision: 9 } })
    expect(heard).toEqual([])
  })

  it("a list read before home removed the chat does not bring it back", async () => {
    const { source, local, cloud, heard } = setUp("there")
    const { sessions } = await source.index()
    const raw = { ...sessions[0]!, id: "sess-1", gatewayId: undefined }
    const { index } = local.source
    const before = await index()
    let answer = () => {}
    const waits = new Promise<void>((resolve) => (answer = resolve))
    local.source.index = async () => waits.then(() => before)
    const listed = source.index()
    local.emit({ kind: "session-removed", sessionId: "sess-1", revision: 3 })
    answer()
    expect((await listed).sessions).toEqual([])
    heard.length = 0
    cloud.emit({ kind: "session", session: { ...raw, revision: 9 } })
    expect(heard).toEqual([])
    local.emit({ kind: "session", session: { ...raw, title: "Restored", revision: 4 } })
    expect(heard).toMatchObject([{ session: { id: MOVED, title: "Restored" } }])
  })

  it("keeps the newest it heard when a list is older than that", async () => {
    const { source, local, cloud, heard } = setUp("there")
    const { sessions } = await source.index()
    const raw = { ...sessions[0]!, id: "sess-1", gatewayId: undefined }
    cloud.emit({ kind: "session", session: { ...raw, preview: "newest", revision: 20 } })
    const again = await source.index()
    expect(again.sessions).toMatchObject([{ preview: "newest", revision: 21 }])
    heard.length = 0
    local.emit({ kind: "session", session: { ...raw, title: "Renamed", revision: 2 } })
    expect(heard).toMatchObject([{ session: { title: "Renamed", revision: 22 } }])
  })

  it("answers a slow list with the places known by then", async () => {
    const { source, cloud, go } = setUp("going")
    const { index } = cloud.source
    let answer = () => {}
    const waits = new Promise<void>((resolve) => (answer = resolve))
    cloud.source.index = async () => waits.then(() => index())
    const listed = source.index()
    await Promise.resolve()
    go("here")
    answer()
    expect((await listed).chatPlaces).toEqual([at("here")])
  })

  it("deletes it at home when it just came home and is still listed on the box", async () => {
    const { source, local, cloud, go } = setUp("there")
    await source.index()
    go("here")
    await source.delete(MOVED, "person")
    expect(local.source.delete).toHaveBeenCalledWith("sess-1", "person")
    expect(cloud.source.delete).not.toHaveBeenCalled()
  })

  it("reads the list again for a place heard after a list that could not wait for it", async () => {
    const { source, local, heard, go, chatPlaces } = setUp("going")
    let answer = () => {}
    const waits = new Promise<void>((resolve) => (answer = resolve))
    chatPlaces.read = async () => {
      await waits
      go("there")
      return []
    }
    local.source.index = async () => {
      throw new Error("offline")
    }
    await source.index()
    heard.length = 0
    answer()
    await vi.waitFor(() =>
      expect(heard.map((each) => each.kind)).toEqual(["chat-places", "resync"]),
    )
  })

  it("says the new id with the place, before anything is heard under it", () => {
    const { heard, go } = setUp("going")
    go("there")
    expect(heard[0]).toMatchObject({
      kind: "chat-places",
      listedAs: { "sess-1": MOVED },
    })
  })

  it("reads the list again only when a place changes the id it is listed under", async () => {
    const { heard, go } = setUp("here")
    go("going")
    expect(heard.map((each) => each.kind)).toEqual(["chat-places"])
    go("there")
    expect(heard.map((each) => each.kind)).toEqual([
      "chat-places",
      "chat-places",
      "resync",
    ])
  })
})
