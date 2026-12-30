import { describe, expect, it, vi } from "vitest"
import { CallFailed, NessaRpcError } from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { cloudChangesMs } from "../../../cloud/adapters/gateway/follow"
import { CloudRefused } from "../../../cloud/model/refusal"
import {
  partContract,
  refusalFrom,
  type PartWorld,
  type TestWeather,
} from "../../../cloud/testing/part-contract"
import { standInWorld } from "../../../cloud/testing/stand-in-world"
import type { FolderChange } from "../../model/library-folders"
import { gatewayFolders, type GatewayFoldersPorts, type LibraryCalls } from "./folders"
import { foldersWhenUsed } from "./folders-when-used"

const id = (index: number) => index.toString(16).padStart(32, "0")
const project = "ch_aaaaaaaaaa"
const ref = (index: number, gatewayId = "local") => ({ gatewayId, folderId: id(index) })
const artifact = (index: number, gatewayId = "local") => ({
  gatewayId,
  artifactId: id(index),
})

interface Kept {
  name: string
  place: { folderId?: string; projectId?: string }
  projectId?: string
  reach?: "group"
  change: number
}
type Params = Record<string, unknown>

const wired = ({ change, ...kept }: Kept) => ({ ...kept, revision: change })

function scriptedGateway(count = 1) {
  const { ports, setWeather: standInWeather, passTime } = standInWorld()
  let weather: TestWeather = { kind: "fine" }
  const folders = new Map<string, Kept>()
  const artifacts = new Map<string, Kept>([
    [id(900), { name: "plan.md", place: {}, change: 4 }],
  ])
  for (let index = 1; index <= count; index += 1)
    folders.set(id(index), { name: `Folder ${index}`, place: {}, change: 1 })
  const done = new Map<string, { asked: string; gave: unknown }>()
  const asked: { method: string; params: Params }[] = []
  const once = (method: string, params: Params, run: () => unknown) => {
    const wanted = JSON.stringify([method, params])
    const before = done.get(String(params["requestId"]))
    if (before && before.asked !== wanted)
      throw new NessaRpcError("request_reused", "No.")
    const gave = before ? before.gave : run()
    done.set(String(params["requestId"]), { asked: wanted, gave })
    return gave
  }
  const keptIn = (all: Map<string, Kept>, wanted: unknown, code: string) => {
    const kept = all.get(String(wanted))
    if (!kept) throw new NessaRpcError(code, "No.")
    return kept
  }
  const folderOf = (params: Params) =>
    keptIn(folders, params["folderId"], "folder_not_found")
  const artifactOf = (params: Params) =>
    keptIn(artifacts, params["artifactId"], "artifact_not_found")
  const rename = (kept: Kept, params: Params) => {
    if (kept.name !== params["ifName"]) throw new NessaRpcError("revision_moved", "No.")
    kept.name = String(params["name"])
    kept.change += 1
  }
  const folderAnswer = (params: Params, folderId: unknown) => {
    const { name, place, change } = folderOf({ folderId })
    return {
      requestId: params["requestId"],
      folder: { folderId, name, place, revision: change },
    }
  }
  const placement = (params: Params, artifactId: unknown) => ({
    requestId: params["requestId"],
    artifactId,
    ...wired(artifacts.get(String(artifactId))!),
  })
  const answers: Record<string, (params: Params) => unknown> = {
    "folders.list": ({ after }) => {
      const from = Number(after ?? 0)
      const all = [...folders].map(([folderId, kept]) => ({
        folderId,
        reach: "own",
        ...wired(kept),
      }))
      return {
        items: all.slice(from, from + 50),
        ...(from + 50 < all.length ? { next: String(from + 50) } : {}),
      }
    },
    "folders.create": (params) => {
      const folderId = id(500 + folders.size)
      folders.set(folderId, {
        name: String(params["name"]),
        place: params["place"] as Kept["place"],
        change: 1,
      })
      return folderAnswer(params, folderId)
    },
    "folders.rename": (params) => {
      rename(folderOf(params), params)
      return folderAnswer(params, params["folderId"])
    },
    "folders.delete": (params) => {
      folderOf(params)
      folders.delete(String(params["folderId"]))
      return { requestId: params["requestId"], applied: true }
    },
    "artifacts.createBlank": (params) => {
      const artifactId = id(1000 + artifacts.size)
      artifacts.set(artifactId, {
        name: String(params["name"]),
        place: params["place"] as Kept["place"],
        change: 1,
      })
      return placement(params, artifactId)
    },
    "artifacts.rename": (params) => {
      rename(artifactOf(params), params)
      return placement(params, params["artifactId"])
    },
    "artifacts.move": (params) => {
      const kept = artifactOf(params)
      kept.place = params["place"] as Kept["place"]
      kept.change += 1
      return placement(params, params["artifactId"])
    },
  }
  const newest: GatewayFoldersPorts["newest"] = async ({ artifactId }) => {
    const { name, change } = keptIn(artifacts, artifactId, "artifact_not_found")
    const version = {
      artifactId,
      version: 1,
      name,
      digest: `sha256:${"0".repeat(64)}`,
      mediaType: "text/markdown",
      size: 1,
      author: { kind: "person", person: "you" },
      recordedAt: 7,
    } as const
    return { version, named: false, change, edits: [], editable: false }
  }
  const request = async (method: string, given: object) => {
    const params = given as Params
    asked.push({ method, params })
    if (weather.kind === "slow")
      await new Promise<void>((resolve) => void ports.after(1, resolve))
    if (weather.kind === "absent") throw refusing("not_supported")
    const answer = answers[method]
    const gave =
      "requestId" in params
        ? once(method, params, () => answer?.(params))
        : answer?.(params)
    if (weather.kind === "malformed") return { nonsense: true }
    if (weather.kind === "lost") throw losing()
    if (weather.kind === "outage") throw new NessaRpcError("unavailable", "No.")
    return gave
  }
  const { calls } = answeringClient(
    Object.fromEntries(
      Object.keys(answers).map((method) => [
        method,
        (params: object) => request(method, params),
      ]),
    ) as Answers,
  )
  const connect = async (): Promise<LibraryCalls> => {
    if (weather.kind === "offline") throw new Error("not connected")
    if (weather.kind === "refused") throw new CloudRefused(weather.refusal)
    return calls
  }
  return {
    asked,
    artifacts,
    folders,
    connect,
    newest,
    request,
    after: ports.after,
    passTime,
    setWeather: (next: TestWeather) => {
      weather = next
      standInWeather(next)
    },
  }
}

type Scripted = ReturnType<typeof scriptedGateway>

const foldersOf = (here: Scripted, there?: Scripted) =>
  gatewayFolders({
    gatewayIds: () => (there ? ["local", "box"] : ["local"]),
    clientOf: (gatewayId) => (gatewayId === "box" && there ? there : here).connect(),
    newest: here.newest,
    changes: [],
    after: here.after,
  })

partContract<FolderChange>("the gateway's folders", (): PartWorld<FolderChange> => {
  const gateway = scriptedGateway()
  const part = foldersOf(gateway)
  return {
    part,
    read: part.folders,
    change: { kind: "rename", folder: ref(1), from: "Folder 1", name: "Trips" },
    other: { kind: "create", gatewayId: "local", name: "New folder" },
    setWeather: gateway.setWeather,
    passTime: gateway.passTime,
    changeElsewhere: async () => {
      await gateway.request("folders.delete", { requestId: "elsewhere", folderId: id(1) })
    },
  }
})

describe("the gateway's folders", () => {
  it("[DEVRUN-008|test|library-outage] keeps the run of an outage, not of a refusal", async () => {
    const outOf = (code: string) =>
      new NessaRpcError(code, "No.", undefined, "7K2MQ4RT9XWB")
    const refusedWith = async (cause: Error) => {
      const { calls } = answeringClient({})
      const failing: LibraryCalls = {
        artifacts: {
          ...calls.artifacts,
          deleteFolder: async () => {
            throw cause
          },
        },
      }
      const { newest, after } = scriptedGateway()
      const part = gatewayFolders({
        gatewayIds: () => ["local"],
        clientOf: async () => failing,
        newest,
        changes: [],
        after,
      })
      return refusalFrom(part.change("one", { kind: "delete", folder: ref(1) }))
    }
    expect(await refusedWith(outOf("unavailable"))).toEqual({
      kind: "unavailable",
      runId: "7K2MQ4RT9XWB",
    })
    expect(await refusedWith(outOf("folder_not_found"))).toEqual({ kind: "gone" })
    const late = new CallFailed("folders.delete", "timed_out", "unknown", {
      runId: "7K2MQ4RT9XWB",
    })
    expect(await refusedWith(late)).toEqual({ kind: "unanswered", runId: "7K2MQ4RT9XWB" })
  })

  it("[LIBACT-011|test|every-folder-once] reads every page, with the project and owner the computer gives each folder", async () => {
    const gateway = scriptedGateway(120)
    gateway.folders.set(id(1), {
      name: "Outer",
      place: { projectId: project },
      projectId: project,
      reach: "group",
      change: 1,
    })
    gateway.folders.set(id(2), {
      name: "In",
      place: { folderId: id(1) },
      projectId: project,
      change: 1,
    })
    const all = await foldersOf(gateway).folders()
    expect(all).toHaveLength(120)
    expect(all.slice(0, 3)).toEqual([
      { ...ref(1), name: "Outer", channelId: project, reach: "group" },
      { ...ref(2), name: "In", channelId: project, reach: "own" },
      { ...ref(3), name: "Folder 3", reach: "own" },
    ])
  })

  it("[LIBACT-011|test|one-computer-away] keeps the folders of a computer that went away, and shows the others", async () => {
    const here = scriptedGateway()
    const there = scriptedGateway(2)
    const part = foldersOf(here, there)
    there.setWeather({ kind: "offline" })
    expect(await part.folders()).toHaveLength(1)
    there.setWeather({ kind: "fine" })
    expect(await part.folders()).toHaveLength(3)
    there.setWeather({ kind: "offline" })
    expect(await part.folders()).toHaveLength(3)
    here.setWeather({ kind: "offline" })
    expect(await refusalFrom(part.folders())).toEqual({ kind: "offline" })
  })

  it("[LIBACT-011|test|late-list] a list that arrives late never brings back an old folder", async () => {
    const held = { local: [] as (() => void)[], box: [] as (() => void)[] }
    let name = "Old"
    const clientOf = async (gatewayId: string): Promise<LibraryCalls> =>
      answeringClient({
        "folders.list": async () => {
          const folder = {
            folderId: id(1),
            name,
            place: {},
            reach: "own" as const,
            revision: 1,
          }
          await new Promise<void>((resolve) =>
            held[gatewayId === "box" ? "box" : "local"].push(resolve),
          )
          return { items: [folder] }
        },
      }).calls
    let localAway = false
    const { newest, after } = scriptedGateway()
    const part = gatewayFolders({
      gatewayIds: () => ["local", "box"],
      clientOf: (gatewayId) =>
        localAway && gatewayId === "local"
          ? Promise.reject(new Error("away"))
          : clientOf(gatewayId),
      newest,
      changes: [],
      after,
    })
    const names = (all: readonly { name: string }[]) => all.map((each) => each.name)
    const older = part.folders()
    await vi.waitFor(() => expect(held.box).toHaveLength(1))
    name = "New"
    const newer = part.folders()
    await vi.waitFor(() => expect(held.box).toHaveLength(2))
    held.local[1]?.()
    await new Promise((resolve) => setTimeout(resolve))
    held.local[0]?.()
    held.box[0]?.()
    expect(names(await older)).toEqual(["Old", "Old"])
    held.box[1]?.()
    expect(names(await newer)).toEqual(["New", "New"])
    localAway = true
    const last = part.folders()
    await vi.waitFor(() => expect(held.box).toHaveLength(3))
    held.box[2]?.()
    expect(names(await last)).toEqual(["New", "New"])
  })

  it("[LIBACT-011|test|renamed-since] a name typed over another window's is refused, also after a read in between", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    const [{ name: from } = { name: "" }] = await part.folders()
    await gateway.request("folders.rename", {
      requestId: "elsewhere",
      folderId: id(1),
      ifName: from,
      name: "Theirs",
    })
    await part.folders()
    const mine = { kind: "rename", folder: ref(1), from, name: "Mine" } as const
    expect(await refusalFrom(part.change("one", mine))).toEqual({ kind: "changed_since" })
    await part.change("two", { ...mine, from: "Theirs" })
    expect((await part.folders())[0]?.name).toBe("Mine")
  })

  it("[LIBACT-011|test|answer-lost-then-read] a rename sent again after a read is still the same request", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    await part.folders()
    const change = {
      kind: "rename",
      folder: ref(1),
      from: "Folder 1",
      name: "Trips",
    } as const
    gateway.setWeather({ kind: "lost" })
    expect(await refusalFrom(part.change("one", change))).toEqual({ kind: "unanswered" })
    gateway.setWeather({ kind: "fine" })
    await part.folders()
    await part.change("one", change)
    expect(gateway.folders.get(id(1))).toMatchObject({ name: "Trips", change: 2 })
  })

  it("[LIBACT-011|test|places-on-the-wire] a move names the folder, the project it came out to, or nothing", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    const what = { artifact: artifact(900) }
    expect(await part.move("one", { ...what, to: ref(1) })).toBe(5)
    expect(await part.move("two", { ...what, to: null, channelId: project })).toBe(6)
    await part.move("three", { ...what, to: null })
    const places = gateway.asked.map(({ params }) => params["place"])
    expect(places).toEqual([{ folderId: id(1) }, { projectId: project }, {}])
    const away = { ...what, to: ref(1, "box") }
    expect(await refusalFrom(part.move("four", away))).toEqual({ kind: "not_allowed" })
  })

  it("[LIBACT-012|test|new-artifact-where-it-was-made] makes one artifact for one press and gives what opening it needs", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    const wanted = { gatewayId: "local", folderId: id(1), name: "Untitled.md" }
    gateway.setWeather({ kind: "lost" })
    expect(await refusalFrom(part.make("one", wanted))).toEqual({ kind: "unanswered" })
    gateway.setWeather({ kind: "fine" })
    const made = await part.make("one", wanted)
    expect(made).toMatchObject({
      name: "Untitled.md",
      kind: "document",
      version: 1,
      folderId: id(1),
      revision: 1,
    })
    expect(gateway.artifacts.size).toBe(2)
  })

  it("[LIBACT-012|test|renamed-since] names an artifact only as the person saw it", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    const change = {
      kind: "renameArtifact",
      artifact: artifact(900),
      name: "trip.md",
    } as const
    expect(await refusalFrom(part.change("one", { ...change, from: "old.md" }))).toEqual({
      kind: "changed_since",
    })
    await part.change("two", { ...change, from: "plan.md" })
    expect(gateway.artifacts.get(id(900))?.name).toBe("trip.md")
  })

  it("[LIBACT-011|test|looks-again-while-followed] tells every half minute while followed, so an artifact another window moved is listed again", () => {
    const gateway = scriptedGateway()
    const after = vi.fn(gateway.after)
    const part = gatewayFolders({
      gatewayIds: () => ["local"],
      clientOf: gateway.connect,
      newest: gateway.newest,
      changes: [],
      after,
    })
    const changed = vi.fn()
    const stop = part.follow(changed)
    expect(after).toHaveBeenCalledWith(cloudChangesMs, expect.any(Function))
    gateway.passTime()
    expect(changed).toHaveBeenCalledTimes(1)
    gateway.passTime()
    expect(changed).toHaveBeenCalledTimes(2)
    stop()
    gateway.passTime()
    expect(changed).toHaveBeenCalledTimes(2)
  })

  it("[LIBACT-011|test|loads-when-used] is loaded once by the first question", async () => {
    const load = vi.fn(async () => foldersOf(scriptedGateway()))
    const part = foldersWhenUsed(load)
    const changed = vi.fn()
    part.follow(changed)
    expect(load).not.toHaveBeenCalled()
    await Promise.all([part.folders(), part.folders()])
    await part.change("one", { kind: "create", gatewayId: "local", name: "New" })
    await part.move("two", { artifact: artifact(900), to: null })
    expect(load).toHaveBeenCalledTimes(1)
    expect(changed).toHaveBeenCalledTimes(2)
  })
})
