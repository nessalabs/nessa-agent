/**
 * The "New channel" flow's commands over a store: what it asks, in what
 * order, what a Create sends, and what a made or refused channel leaves.
 */
import { describe, expect, it } from "vitest"
import { modelForNextTurn } from "../../application/workspace-state"
import { makeDesktopStore } from "../../../store"
import {
  ChannelCreationError,
  type ChannelSource,
  type DroppedPath,
  type PathDropWatch,
  type PathPicker,
} from "../../application/ports"
import { createQuestionFlights } from "../../application/question-flights"
import { channelRules } from "../../model/channel-draft"
import { defaultModel } from "../../model/workspace-index"
import { listedModels } from "../../../../test/listed-models"
import type { Channel } from "../../model/workspace-index"
import {
  fakeSource,
  keptFilter,
  listCatalog,
  roomyGrid,
  settle,
  testIndex,
} from "../../testing"
import { inMemoryChannels } from "../in-memory/in-memory-channels"
import { workspaceActions } from "./slice"
import {
  addChannelResources,
  chooseChannelFolder,
  closeChannelCreation,
  createChannel,
  draftChannel,
  loadWorkspace,
  openChannelCreation,
  readChannelOwners,
  removeChannelResource,
  setChannelCoordinator,
  setChannelDefaults,
  showContent,
  watchChannelDrops,
} from "./commands"

/** Pickers that answer what the test queued, a cancel when nothing is. */
function queuedPaths() {
  const folders: (string | null)[] = []
  const resources: string[][] = []
  const asked: string[] = []
  const watches = new Set<PathDropWatch>()
  const paths: PathPicker = {
    drops: (watch) => {
      watches.add(watch)
      return () => watches.delete(watch)
    },
    home: async () => "/home/person",
    folder: async () => {
      asked.push("folder")
      return folders.shift() ?? null
    },
    resources: async (kind) => {
      asked.push(kind)
      return resources.shift() ?? []
    },
  }
  return { paths, folders, resources, asked, watches }
}

/** The source's index, which a channel made through `channels()` joins, as a real source's does. */
const index = testIndex()
const listed = index.channels as Channel[]

async function storeWith(options: { channels?: ChannelSource; paths?: PathPicker } = {}) {
  let next = 0
  listed.splice(0, listed.length, ...testIndex().channels)
  const source = fakeSource(index)
  const store = makeDesktopStore({
    workspace: source,
    now: () => 1000,
    newId: () => `id-${++next}`,
    measure: () => roomyGrid,
    overviewFilter: keptFilter(),
    questionFlights: createQuestionFlights(),
    ...options,
  })
  listCatalog(store)
  await store.dispatch(loadWorkspace())
  await settle()
  return { store, source }
}

/** A channel source whose channels the store's source lists from then on. */
function channels() {
  return inMemoryChannels({
    add: (made) => {
      const channel = { ...made, sectionId: "starred" }
      listed.push(channel)
      return channel
    },
  })
}

const flowOf = (store: Awaited<ReturnType<typeof storeWith>>["store"]) =>
  store.getState().workspace.channelCreation

describe("opening", () => {
  it("opens over the panes, where the window can make channels", async () => {
    const { store } = await storeWith({ channels: channels() })
    store.dispatch(showContent({ content: "agents" }))
    store.dispatch(openChannelCreation())
    const flow = flowOf(store)
    expect(flow?.draft.model).toEqual(defaultModel(listedModels()))
    expect(store.getState().workspace.content).toBe("panes")
  })

  it("AGENTSEL-011: opens nothing on a gateway none of whose channels the window holds yet", async () => {
    const { store } = await storeWith({ channels: channels() })
    store.dispatch(openChannelCreation("box-1"))
    expect(flowOf(store)).toBeNull()
  })

  it("opens nothing where the window cannot make channels", async () => {
    const { store } = await storeWith()
    store.dispatch(openChannelCreation())
    expect(flowOf(store)).toBeNull()
    expect(store.getState().workspace.channelMaking).toEqual({
      creatable: false,
      pickable: false,
      sources: false,
      home: null,
    })
  })

  it("reads the home folder once, where there are pickers", async () => {
    const { paths } = queuedPaths()
    const { store } = await storeWith({ channels: channels(), paths })
    store.dispatch(openChannelCreation())
    await settle()
    expect(store.getState().workspace.channelMaking.home).toBe("/home/person")
  })
})

describe("the draft", () => {
  it("takes where issues come from and sends the repository", async () => {
    const source = { ...channels(), issueSources: true }
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    store.dispatch(
      draftChannel({ change: { issues: { kind: "github", repository: "o/r" } } }),
    )
    expect(flowOf(store)?.draft.issues).toEqual({ kind: "github", repository: "o/r" })
    store.dispatch(draftChannel({ change: { issues: undefined } }))
    expect(flowOf(store)?.draft.issues).toBeUndefined()
  })

  it("keeps the owners the gateway lists, and sends the team picked", async () => {
    const team = {
      owner: { kind: "group" as const, id: "g-design" },
      name: "Design",
      people: 5,
    }
    const you = { owner: { kind: "person" as const, id: "p-you" }, name: null, people: 1 }
    const source = { ...channels(), ownerChoices: () => Promise.resolve([you, team]) }
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    await store.dispatch(readChannelOwners())
    expect(flowOf(store)?.owners).toEqual([you, team])
    store.dispatch(draftChannel({ change: { name: "a", owner: team.owner } }))
    await store.dispatch(createChannel())
    expect(source.calls.at(-1)?.draft.owner).toEqual(team.owner)
  })

  it("drops owners read for an opening that has closed", async () => {
    const stale = [
      { owner: { kind: "person" as const, id: "p-you" }, name: null, people: 1 },
      { owner: { kind: "group" as const, id: "g-old" }, name: "Old", people: 2 },
    ]
    const answers: ((value: typeof stale) => void)[] = []
    const source = {
      ...channels(),
      ownerChoices: () => new Promise<typeof stale>((resolve) => answers.push(resolve)),
    }
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    const reading = store.dispatch(readChannelOwners())
    store.dispatch(closeChannelCreation())
    store.dispatch(openChannelCreation())
    answers[0]?.(stale)
    await reading
    expect(flowOf(store)?.owners).toEqual([])
  })

  it("takes the folder and resources the pickers chose; a cancel changes nothing", async () => {
    const { paths, folders, resources, asked } = queuedPaths()
    const { store } = await storeWith({ channels: channels(), paths })
    store.dispatch(openChannelCreation())
    folders.push("/work/site")
    await store.dispatch(chooseChannelFolder())
    expect(flowOf(store)?.draft.folder).toBe("/work/site")
    await store.dispatch(chooseChannelFolder())
    expect(flowOf(store)?.draft.folder).toBe("/work/site")
    resources.push(["/work/a.md", "/work/b.md"], ["/work/docs", "/work/a.md"])
    await store.dispatch(addChannelResources({ kind: "files" }))
    await store.dispatch(addChannelResources({ kind: "folders" }))
    expect(flowOf(store)?.draft.resources).toEqual([
      "/work/a.md",
      "/work/b.md",
      "/work/docs",
    ])
    expect(flowOf(store)?.kinds).toEqual({
      "/work/a.md": "file",
      "/work/b.md": "file",
      "/work/docs": "folder",
    })
    store.dispatch(removeChannelResource({ path: "/work/b.md" }))
    expect(flowOf(store)?.draft.resources).toEqual(["/work/a.md", "/work/docs"])
    expect(asked).toEqual(["folder", "folder", "files", "folders"])
  })

  it("keeps as many resources as a channel holds, and says how many did not fit", async () => {
    const { paths, resources } = queuedPaths()
    const { store } = await storeWith({ channels: channels(), paths })
    store.dispatch(openChannelCreation())
    resources.push(
      Array.from({ length: channelRules.maxResources + 2 }, (_, n) => `/r/${n}`),
    )
    await store.dispatch(addChannelResources({ kind: "files" }))
    expect(flowOf(store)?.draft.resources).toHaveLength(channelRules.maxResources)
    expect(flowOf(store)?.leftOut).toBe(2)
  })

  it("takes files and folders dropped while it asks for them, each with its kind", async () => {
    const { paths, watches } = queuedPaths()
    const { store } = await storeWith({ channels: channels(), paths })
    store.dispatch(openChannelCreation())
    const over: boolean[] = []
    const stop = store.dispatch(watchChannelDrops({ dragging: (is) => over.push(is) }))
    let drops = 0
    const land = () => {
      const name = `d${++drops}`
      watches.forEach((watch) => watch.began(name))
      return name
    }
    const answer = (name: string, ...dropped: DroppedPath[]) =>
      watches.forEach((watch) => watch.dropped(name, dropped, 0))
    watches.forEach((watch) => watch.dragging(true))
    expect(over).toEqual([true])
    answer(
      land(),
      { path: "/work/brief.md", kind: "file" },
      { path: "/work/docs", kind: "folder" },
      { path: "/work/brief.md", kind: "file" },
    )
    expect(flowOf(store)?.draft.resources).toEqual(["/work/brief.md", "/work/docs"])
    expect(flowOf(store)?.kinds).toEqual({
      "/work/brief.md": "file",
      "/work/docs": "folder",
    })
    const pending = land()
    expect(flowOf(store)?.landing).toEqual([pending])
    answer(pending, { path: "/work/later.md", kind: "file" })
    expect(flowOf(store)?.draft.resources).toEqual([
      "/work/brief.md",
      "/work/docs",
      "/work/later.md",
    ])
    expect(flowOf(store)?.landing).toEqual([])
    // Landed here, then the flow closed and another opened before the paths
    // came: they belong to neither.
    const late = land()
    store.dispatch(closeChannelCreation())
    store.dispatch(openChannelCreation())
    answer(late, { path: "/work/late.md", kind: "file" })
    expect(flowOf(store)?.draft.resources).toEqual([])
    stop()
    expect(watches.size).toBe(0)
  })

  it("waits to create while a drop's paths are still coming, then sends them", async () => {
    const { paths, watches } = queuedPaths()
    const source = channels()
    const { store } = await storeWith({ channels: source, paths })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "drops" } }))
    const stop = store.dispatch(watchChannelDrops({ dragging: () => {} }))
    watches.forEach((watch) => watch.began("d1"))
    expect(await store.dispatch(createChannel())).toBeUndefined()
    expect(flowOf(store)?.creating).toBe(false)
    watches.forEach((watch) =>
      watch.dropped("d1", [{ path: "/work/brief.md", kind: "file" }], 0),
    )
    expect(flowOf(store)?.draft.resources).toEqual(["/work/brief.md"])
    const made = await store.dispatch(createChannel())
    expect(made).toBeDefined()
    expect(listed.find((channel) => channel.id === made)?.name).toBe("drops")
    stop()
  })

  it("counts the paths the host did not look at as not fitting", async () => {
    const { paths, watches } = queuedPaths()
    const { store } = await storeWith({ channels: channels(), paths })
    store.dispatch(openChannelCreation())
    const stop = store.dispatch(watchChannelDrops({ dragging: () => {} }))
    watches.forEach((watch) => watch.began("d1"))
    watches.forEach((watch) =>
      watch.dropped("d1", [{ path: "/work/brief.md", kind: "file" }], 7),
    )
    expect(flowOf(store)?.draft.resources).toEqual(["/work/brief.md"])
    expect(flowOf(store)?.leftOut).toBe(7)
    stop()
  })

  it("watches nothing where the window is never told of a drop", async () => {
    const { store } = await storeWith({ channels: channels() })
    store.dispatch(openChannelCreation())
    const stop = store.dispatch(watchChannelDrops({ dragging: () => {} }))
    expect(() => stop()).not.toThrow()
  })
})

describe("creating", () => {
  it("makes the channel from the draft, lists it, opens it on a new session's home, and closes", async () => {
    const source = channels()
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    store.dispatch(
      draftChannel({ change: { name: " design-review ", notes: "Be brief." } }),
    )
    const made = await store.dispatch(createChannel())
    await settle()
    expect(made).toBe("sample-channel-1")
    expect(source.calls).toEqual([
      {
        requestId: expect.any(String),
        draft: expect.objectContaining({ name: " design-review ", notes: "Be brief." }),
      },
    ])
    const state = store.getState().workspace
    expect(state.channelCreation).toBeNull()
    expect(state.channels.at(-1)).toEqual(
      expect.objectContaining({ id: "sample-channel-1", name: "design-review" }),
    )
    expect(state.view.channelId).toBe("sample-channel-1")
    const draft = Object.values(state.drafts).find(
      (each) => each.channelId === "sample-channel-1",
    )
    // A new session in it starts on the channel's model.
    expect(draft && modelForNextTurn(state, draft.id)).toEqual(
      defaultModel(listedModels()),
    )
  })

  it("asks nothing without a name", async () => {
    const source = channels()
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    expect(await store.dispatch(createChannel())).toBeUndefined()
    expect(source.calls).toEqual([])
  })

  it("says a refusal beside Create, and sends the same draft again under the same id", async () => {
    const { paths, folders } = queuedPaths()
    const source = channels()
    const { store } = await storeWith({ channels: source, paths })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    folders.push("/")
    await store.dispatch(chooseChannelFolder())
    source.refuse("folder-refused")
    expect(await store.dispatch(createChannel())).toBeUndefined()
    expect(flowOf(store)).toEqual(
      expect.objectContaining({
        failure: "folder-refused",
        creating: false,
      }),
    )
    source.refuse("unavailable")
    await store.dispatch(createChannel())
    await store.dispatch(createChannel())
    const [first, second, third] = source.calls.map((call) => call.requestId)
    expect(second).toBe(first)
    expect(third).toBe(first)
    expect(flowOf(store)).toBeNull()
  })

  it("takes a fresh id once the draft changes after a refusal", async () => {
    const source = channels()
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    source.refuse("unavailable")
    await store.dispatch(createChannel())
    store.dispatch(draftChannel({ change: { name: "b" } }))
    await store.dispatch(createChannel())
    const [first, second] = source.calls.map((call) => call.requestId)
    expect(second).not.toBe(first)
  })

  it("holds the draft while a Create is on its way", async () => {
    let answer: (value: never) => void = () => {}
    const held: ChannelSource = {
      create: () => new Promise((resolve) => (answer = resolve as never)),
    }
    const { store } = await storeWith({ channels: held })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    const creating = store.dispatch(createChannel())
    store.dispatch(draftChannel({ change: { name: "b" } }))
    expect(flowOf(store)?.draft.name).toBe("a")
    expect(flowOf(store)?.creating).toBe(true)
    answer({
      id: "made",
      name: "a",
      sectionId: "s1",
      private: false,
      topic: "",
    } as never)
    await creating
    expect(store.getState().workspace.channels.some((each) => each.id === "made")).toBe(
      true,
    )
  })

  it("lists a channel made after the flow closed, and opens nothing", async () => {
    let answer: (value: never) => void = () => {}
    const held: ChannelSource = {
      create: () => new Promise((resolve) => (answer = resolve as never)),
    }
    const { store } = await storeWith({ channels: held })
    const viewed = store.getState().workspace.view.channelId
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    const creating = store.dispatch(createChannel())
    store.dispatch(closeChannelCreation())
    answer({ id: "made", name: "a", sectionId: "s1", private: false, topic: "" } as never)
    await creating
    const state = store.getState().workspace
    expect(state.channels.some((each) => each.id === "made")).toBe(true)
    expect(state.view.channelId).toBe(viewed)
  })

  it("takes an untyped failure as unavailable", async () => {
    const thrown: ChannelSource = { create: () => Promise.reject(new Error("boom")) }
    const { store } = await storeWith({ channels: thrown })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "a" } }))
    const error = console.error
    console.error = () => {}
    try {
      await store.dispatch(createChannel())
    } finally {
      console.error = error
    }
    expect(flowOf(store)?.failure).toBe("unavailable")
    expect(new ChannelCreationError("limit").reason).toBe("limit")
  })
})

describe("switching the coordinator", () => {
  async function made(coordinator = true) {
    // The source lists a switched channel as switched, as the gateway's list does.
    const kept = channels()
    const source: ChannelSource = {
      ...kept,
      setCoordinator: async (channelId, on, requestId) => {
        const changed = await kept.setCoordinator!(channelId, on, requestId)
        const at = listed.findIndex((each) => each.id === changed.id)
        if (at >= 0) {
          listed[at] = { ...listed[at]!, ...changed }
        }
        return changed
      },
    }
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "switches", coordinator } }))
    const id = await store.dispatch(createChannel())
    if (!id) throw new Error("no channel made")
    await settle()
    const read = () => store.getState().workspace.channels.find((each) => each.id === id)
    return { store, id, read }
  }

  it("off keeps the main chat, and on again is the same one", async () => {
    const { store, id, read } = await made()
    const first = read()?.coordinatorConversationId
    expect(first).toBeDefined()
    expect(read()?.coordinatorOn).toBe(true)
    await expect(
      store.dispatch(setChannelCoordinator({ channelId: id, on: false })),
    ).resolves.toBe(true)
    expect(read()?.coordinatorOn).toBe(false)
    expect(read()?.coordinatorConversationId).toBe(first)
    // The index read again after the switch agrees.
    await settle()
    expect(read()?.coordinatorOn).toBe(false)
    expect(read()?.coordinatorConversationId).toBe(first)
    await store.dispatch(setChannelCoordinator({ channelId: id, on: true }))
    await settle()
    expect(read()?.coordinatorOn).toBe(true)
    expect(read()?.coordinatorConversationId).toBe(first)
  })

  it("a channel made without one still names the main chat it turns on", async () => {
    const { store, id, read } = await made(false)
    expect(read()?.coordinatorOn).toBe(false)
    const main = read()?.coordinatorConversationId
    expect(main).toBeDefined()
    await store.dispatch(setChannelCoordinator({ channelId: id, on: true }))
    await settle()
    expect(read()?.coordinatorOn).toBe(true)
    expect(read()?.coordinatorConversationId).toBe(main)
  })

  it("says it cannot where the window has no way to switch it", async () => {
    const { store } = await storeWith()
    await expect(
      store.dispatch(setChannelCoordinator({ channelId: "any", on: false })),
    ).resolves.toBe(false)
  })
})

describe("choosing a project's model", () => {
  it("PROJDEF-004: the index takes the model the source saved, and keeps it when read again", async () => {
    const kept = channels()
    const source: ChannelSource = {
      ...kept,
      setDefaults: async (channelId, model, requestId) => {
        const changed = await kept.setDefaults!(channelId, model, requestId)
        const at = listed.findIndex((each) => each.id === changed.id)
        if (at >= 0) listed[at] = { ...listed[at]!, ...changed }
        return changed
      },
    }
    const { store } = await storeWith({ channels: source })
    store.dispatch(openChannelCreation())
    store.dispatch(draftChannel({ change: { name: "defaults" } }))
    const id = await store.dispatch(createChannel())
    if (!id) throw new Error("no channel made")
    await settle()
    const read = () => store.getState().workspace.channels.find((each) => each.id === id)
    const before = read()?.defaults
    if (!before) throw new Error("no defaults")
    const model = { provider: "anthropic", modelId: "claude-sonnet-5" }
    expect(before.model).not.toEqual(model)
    const saving = store.dispatch(setChannelDefaults({ channelId: id, model }))
    await expect(saving).resolves.toBe(true)
    expect(read()?.defaults?.model).toEqual(model)
    await settle()
    expect(read()?.defaults?.model).toEqual(model)
  })

  it("PROJDEF-004: a placed channel's saved model replaces the one the index held", async () => {
    const { store } = await storeWith()
    const held = store.getState().workspace.channels[0]
    if (!held) throw new Error("no channel")
    const defaults = {
      model: { provider: "openai", modelId: "gpt-5" },
      access: "auto" as const,
    }
    store.dispatch(workspaceActions.channelPlaced({ channel: { ...held, defaults } }))
    const placed = store.getState().workspace.channels.find((each) => each.id === held.id)
    expect(placed?.defaults).toEqual(defaults)
  })
})
