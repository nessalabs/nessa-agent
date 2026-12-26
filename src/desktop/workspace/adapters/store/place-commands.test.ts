/**
 * Switching where a project runs, over a store: what each step asks of the
 * gateways, in what order, and what the switch shows after each answer.
 */
import { describe, expect, it, vi } from "vitest"
import { makeDesktopStore } from "../../../store"
import {
  ChannelCreationError,
  type ChannelSource,
  type CloudPlaces,
} from "../../application/ports"
import type { CloudKind } from "../../model/cloud-box"
import { createQuestionFlights } from "../../application/question-flights"
import { qualifyEntityId } from "../../model/gateway-id"
import type { Channel, ChannelPlace } from "../../model/workspace-index"
import { fakeSource, keptFilter, roomyGrid, settle, testIndex } from "../../testing"
import {
  cancelPlace,
  confirmPlace,
  loadWorkspace,
  pickPlace,
  placeOf,
  retryPlace,
} from "./commands"

const BOX = "0b9d2f3e-1c4a-4f6b-8a7d-2e5c9f1b3a40"
const BOX_GW = "gw-box"

function cloud(
  options: {
    chosen?: () => CloudKind
    connected?: Awaited<ReturnType<CloudPlaces["connect"]>>
  } = {},
) {
  const asked: string[] = []
  const places: CloudPlaces = {
    chosen: vi.fn(async () => options.chosen?.() ?? "boat"),
    connect: vi.fn(async (cloud) => {
      asked.push(`connect ${cloud}`)
      return options.connected ?? "connected"
    }),
    box: vi.fn(async (cloud) => {
      asked.push(`box ${cloud}`)
      return { gatewayId: BOX_GW, boxId: BOX }
    }),
    reach: vi.fn(async () => {
      asked.push("reach")
    }),
    identity: vi.fn(async () => "mac-identity"),
  }
  return { places, asked }
}

const terra = { provider: "openai", modelId: "gpt-5.6-terra" }
const luna = { provider: "openai", modelId: "gpt-5.6-luna" }
const runs = [{ agent: "codex", model: terra }]

async function storeWith(
  cloudPlaces: CloudPlaces,
  wrap: (real: ChannelSource["setHome"]) => ChannelSource["setHome"] = (real) => real,
  gateways: { rootStartsOn?: typeof terra | null; boxStartsOn?: typeof terra } = {},
) {
  let next = 0
  const index = testIndex()
  const listed = index.channels as Channel[]
  const at = listed.findIndex((each) => each.id === "desktop")
  const startsOn = gateways.rootStartsOn === undefined ? terra : gateways.rootStartsOn
  listed[at] = {
    ...listed[at]!,
    gatewayId: "local",
    notes: "Answer in short sentences.",
    place: { revision: 0, homeBox: null, twins: [] },
    agents: runs,
    ...(startsOn ? { defaults: { model: startsOn, access: "ask" as const } } : {}),
  }
  if (gateways.boxStartsOn)
    listed.push({
      id: qualifyEntityId(BOX_GW, "gateway-conversations"),
      name: "No project",
      sectionId: "labs",
      private: false,
      topic: "",
      gatewayId: BOX_GW,
      agents: runs,
      defaults: { model: gateways.boxStartsOn, access: "ask" },
    })
  // The root as the gateway has it now; immer freezes what the store read.
  const root = { get: () => listed[at]! }
  const created: unknown[][] = []
  const twinFolder = { staged: [] as number[], seeded: false, packs: 0 }
  const folder = [1, 2, 3, 4, 5]
  const DIGEST = `sha256:${"a".repeat(64)}`
  const channels: ChannelSource = {
    packFolder: vi.fn(async () => {
      twinFolder.packs += 1
      return { size: folder.length, digest: DIGEST }
    }),
    readPack: vi.fn(async (_id, _digest, offset) =>
      Uint8Array.from(folder.slice(offset, offset + 2)),
    ),
    seedFolder: vi.fn(async (_id, piece) => {
      if (twinFolder.seeded) return { received: piece.size, seeded: true }
      if (piece.digest === DIGEST && piece.offset === twinFolder.staged.length)
        twinFolder.staged.push(...piece.data)
      if (twinFolder.staged.length === folder.length) twinFolder.seeded = true
      return { received: twinFolder.staged.length, seeded: twinFolder.seeded }
    }),
    create: vi.fn(async (draft, requestId) => {
      created.push([draft, requestId])
      return { ...root.get(), id: qualifyEntityId(BOX_GW, "ch_twin") }
    }),
    setHome: wrap(
      vi.fn(async (_id, version, home) => {
        const place: ChannelPlace = {
          revision: version + 1,
          homeBox: home?.box ?? null,
          twins: home
            ? [{ box: home.box, channel: home.channel }]
            : root.get().place!.twins,
        }
        // The window's join of the root with its twin, as the source makes it.
        const twin = home ? qualifyEntityId(BOX_GW, home.channel) : undefined
        listed[at] = {
          ...root.get(),
          place,
          places: {
            home: twin ?? "desktop",
            on: twin ? { local: "desktop", [BOX_GW]: twin } : { local: "desktop" },
          },
        }
        return root.get()
      }),
    ),
  }
  const source = fakeSource(index)
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    channels,
    cloudPlaces,
  })
  await store.dispatch(loadWorkspace())
  await settle()
  const phase = () => store.getState().workspace.places.desktop
  return { store, channels, created, phase, root, source, twinFolder }
}

describe("switching where a project runs", () => {
  it("says the sessions that stay, then signs in, finds the box, makes the twin and commits", async () => {
    const { places, asked } = cloud()
    const { store, channels, created, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    // Two of the project's sessions work on this Mac and stay there.
    expect(phase()).toMatchObject({ phase: "confirming", target: "cloud" })
    expect(phase()?.phase === "confirming" && phase()).toMatchObject({
      working: [{ count: 2 }],
    })
    expect(channels.setHome).not.toHaveBeenCalled()
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    // Each step asks for the box again.
    expect(asked).toEqual([
      "connect boat",
      "box boat",
      "box boat",
      "reach",
      "box boat",
      "box boat",
    ])
    // The twin step and the commit both ask for the twin, under one request
    // id, so the box answers the same channel both times.
    expect(created.map((each) => each[1])).toEqual([
      "home-mac-identity-desktop",
      "home-mac-identity-desktop",
    ])
    expect(created[0]?.[0]).toMatchObject({
      gatewayId: BOX_GW,
      coordinator: false,
      // The root's notes never change, so its twin is told the same.
      notes: "Answer in short sentences.",
      resources: [],
      twinOf: { gateway: "mac-identity", channel: "desktop" },
    })
    expect(channels.setHome).toHaveBeenCalledWith(
      "desktop",
      0,
      { box: BOX, channel: "ch_twin" },
      expect.any(String),
    )
    expect(placeOf(store.getState().workspace, "desktop")).toBe("cloud")
  })

  it("AGENTSEL-011: makes the twin on the project's own starting model", async () => {
    const { places } = cloud()
    const { store, created, phase } = await storeWith(places, undefined, {
      boxStartsOn: luna,
    })
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(created[0]?.[0]).toMatchObject({ model: terra })
  })

  it("AGENTSEL-011: a project with no starting model of its own makes its twin on the box's", async () => {
    const { places } = cloud()
    const { store, created, phase } = await storeWith(places, undefined, {
      rootStartsOn: null,
      boxStartsOn: luna,
    })
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(created[0]?.[0]).toMatchObject({ model: luna })
  })

  it("AGENTSEL-011: makes no twin on a guess when neither the project nor a held box says what to start on", async () => {
    const { places } = cloud()
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { store, created, channels, phase } = await storeWith(places, undefined, {
      rootStartsOn: null,
    })
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "failed" }))
    expect(created).toEqual([])
    expect(channels.setHome).not.toHaveBeenCalled()
    error.mockRestore()
  })

  it("copies the project's folder into the twin before the twin step answers, once", async () => {
    const { places } = cloud()
    const { store, channels, phase, twinFolder } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(twinFolder).toMatchObject({ staged: [1, 2, 3, 4, 5], seeded: true })
    expect(twinFolder.packs).toBe(1)
    expect(vi.mocked(channels.readPack!).mock.calls.map((call) => call[2])).toEqual([
      0, 2, 4,
    ])
    expect(vi.mocked(channels.seedFolder!).mock.calls[0]?.[0]).toBe(
      qualifyEntityId(BOX_GW, "ch_twin"),
    )
  })

  it("stops at the twin step when the folder is too big to copy", async () => {
    const { places } = cloud()
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { store, channels, phase } = await storeWith(places)
    vi.mocked(channels.packFolder!).mockRejectedValueOnce(
      new ChannelCreationError("folder-too-large"),
    )
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({ phase: "failed", cause: "tooLarge" }),
    )
    expect(channels.setHome).not.toHaveBeenCalled()
    error.mockRestore()
  })

  it("[PROJPLACE-002|test|the-default-cloud-is-used-to-the-end] keeps to the default cloud it began with, also when the default changes on the way", async () => {
    let chosen: CloudKind = "agent37"
    const { places, asked } = cloud({ chosen: () => chosen })
    vi.mocked(places.reach).mockImplementation(async () => {
      chosen = "boat"
    })
    const { store, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(new Set(asked)).toEqual(new Set(["connect agent37", "box agent37"]))
    expect(places.chosen).toHaveBeenCalledTimes(1)
  })

  it("[PROJPLACE-002|test|try-again-takes-the-default-as-it-is-now] asks for the default again on Try again", async () => {
    let chosen: CloudKind = "agent37"
    const { places, asked } = cloud({ chosen: () => chosen })
    vi.mocked(places.connect).mockResolvedValueOnce("not-connected")
    const { store, channels, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({
        phase: "failed",
        cause: "notConnected",
        cloud: "agent37",
      }),
    )
    expect(asked).toEqual([])
    expect(channels.setHome).not.toHaveBeenCalled()
    chosen = "boat"
    store.dispatch(retryPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(new Set(asked)).toEqual(new Set(["connect boat", "box boat", "reach"]))
  })

  it.each([
    ["failed", "signIn"],
    ["locked", "locked"],
  ] as const)("stops when the cloud answers %s", async (connected, cause) => {
    const { places, asked } = cloud({ connected })
    const { store, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({ phase: "failed", cause, cloud: "boat" }),
    )
    expect(asked).toEqual(["connect boat"])
  })

  it.each(["chosen", "connect"] as const)(
    "says that the cloud could not be asked when %s fails",
    async (asks) => {
      const { places } = cloud()
      vi.mocked(places[asks]).mockRejectedValueOnce(new Error("no answer"))
      const { store, phase } = await storeWith(places)
      store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
      store.dispatch(confirmPlace("desktop"))
      await vi.waitFor(() =>
        expect(phase()).toMatchObject({ phase: "failed", cause: "cloud" }),
      )
      const failed = phase()
      expect(failed?.phase === "failed" && failed.cloud).toBe(
        asks === "connect" ? "boat" : undefined,
      )
    },
  )

  it("connects the cloud first, and goes back to the Mac with the commit alone", async () => {
    const { places, asked } = cloud()
    const { store, channels, phase, root } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(asked[0]).toBe("connect boat")
    expect(root.get().place?.homeBox).toBe(BOX)
    asked.length = 0
    // Back home: nothing works on the box, so no question; no cloud step.
    store.dispatch(pickPlace({ channelId: "desktop", to: "here" }))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(asked).toEqual([])
    expect(channels.setHome).toHaveBeenLastCalledWith(
      "desktop",
      1,
      null,
      expect.any(String),
    )
    expect(placeOf(store.getState().workspace, "desktop")).toBe("here")
  })

  it("records a pick before asking the cloud anything, so a slow answer never overrides a newer pick", async () => {
    const { places, asked } = cloud()
    let answer!: (cloud: CloudKind) => void
    vi.mocked(places.chosen).mockImplementationOnce(
      () => new Promise((resolve) => (answer = resolve)),
    )
    const { store, channels, phase } = await storeWith(places)
    // Nothing works on this Mac in a project of its own: no question.
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    if (phase()?.phase === "confirming") store.dispatch(confirmPlace("desktop"))
    expect(phase()).toMatchObject({ phase: "moving", step: "signIn" })
    store.dispatch(pickPlace({ channelId: "desktop", to: "here" }))
    expect(phase()).toMatchObject({ phase: "settled" })
    answer("boat")
    await settle()
    expect(phase()).toMatchObject({ phase: "settled" })
    expect(asked).toEqual([])
    expect(channels.setHome).not.toHaveBeenCalled()
    expect(placeOf(store.getState().workspace, "desktop")).toBe("here")
  })

  it("lets a cancel change nothing", async () => {
    const { places } = cloud()
    const { store, channels, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(cancelPlace("desktop"))
    expect(phase()).toMatchObject({ phase: "settled" })
    expect(channels.setHome).not.toHaveBeenCalled()
  })

  it("says a place changed elsewhere, and a retry reads the new version", async () => {
    const { places } = cloud()
    let refuse = true
    let setHome = vi.fn<NonNullable<ChannelSource["setHome"]>>()
    const { store, phase } = await storeWith(places, (real) => {
      setHome = vi.fn(
        async (...args: Parameters<NonNullable<ChannelSource["setHome"]>>) => {
          if (refuse) throw new ChannelCreationError("place-changed")
          return real!(...args)
        },
      )
      return setHome
    })
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({ phase: "failed", cause: "changed" }),
    )
    refuse = false
    store.dispatch(retryPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(setHome).toHaveBeenCalledTimes(2)
  })

  it("keeps a yes the window has not read yet unconfirmed, and Try again settles it", async () => {
    const { places } = cloud()
    const { store, phase, source } = await storeWith(places)
    // The gateway takes the switch, but the read after it fails: the window
    // still routes new sessions to this Mac, so the switch does not settle.
    source.refuse("index", "unavailable")
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({ phase: "failed", cause: "lost", target: "cloud" }),
    )
    expect(placeOf(store.getState().workspace, "desktop")).toBe("here")
    source.refuse("index", undefined)
    store.dispatch(retryPlace("desktop"))
    await vi.waitFor(() => expect(phase()).toMatchObject({ phase: "settled" }))
    expect(placeOf(store.getState().workspace, "desktop")).toBe("cloud")
  })

  it("stops at the step that failed and says which", async () => {
    const { places } = cloud()
    vi.mocked(places.reach).mockRejectedValueOnce(new Error("asleep"))
    const error = vi.spyOn(console, "error").mockImplementation(() => {})
    const { store, channels, phase } = await storeWith(places)
    store.dispatch(pickPlace({ channelId: "desktop", to: "cloud" }))
    store.dispatch(confirmPlace("desktop"))
    await vi.waitFor(() =>
      expect(phase()).toMatchObject({ phase: "failed", cause: "unreachable" }),
    )
    expect(channels.setHome).not.toHaveBeenCalled()
    error.mockRestore()
  })
})
