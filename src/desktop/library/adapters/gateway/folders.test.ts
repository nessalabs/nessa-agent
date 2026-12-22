import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "@nessa/client"
import { createArtifactsApi } from "../../../../../packages/nessa-client/src/presentation/artifacts-api"
import { createLibraryApi } from "../../../../../packages/nessa-client/src/presentation/library-api"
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
import { gatewayFolders, type LibraryClient } from "./folders"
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
  place: { folderId?: string; channelId?: string }
  change: number
}
type Params = Record<string, unknown>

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
      throw new NessaRpcError("request_conflict", "No.")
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
    if (kept.change !== params["expectedChange"])
      throw new NessaRpcError("stale_change", "No.")
    kept.name = String(params["name"])
    kept.change += 1
  }
  const folderAnswer = (params: Params, folderId: unknown) => ({
    requestId: params["requestId"],
    folder: { folderId, ...folders.get(String(folderId)) },
  })
  const placement = (params: Params, artifactId: unknown) => ({
    requestId: params["requestId"],
    artifactId,
    ...artifacts.get(String(artifactId)),
  })
  const answers: Record<string, (params: Params) => unknown> = {
    "folder.list": ({ cursor }) => {
      const from = Number(cursor ?? 0)
      const all = [...folders].map(([folderId, kept]) => ({ folderId, ...kept }))
      return {
        folders: all.slice(from, from + 50),
        ...(from + 50 < all.length ? { next: String(from + 50) } : {}),
      }
    },
    "folder.create": (params) => {
      const folderId = id(500 + folders.size)
      folders.set(folderId, {
        name: String(params["name"]),
        place: params["place"] as Kept["place"],
        change: 1,
      })
      return folderAnswer(params, folderId)
    },
    "folder.rename": (params) => {
      rename(folderOf(params), params)
      return folderAnswer(params, params["folderId"])
    },
    "folder.delete": (params) => {
      folderOf(params)
      folders.delete(String(params["folderId"]))
      return { requestId: params["requestId"], applied: true }
    },
    "artifact.create": (params) => {
      const artifactId = id(1000 + artifacts.size)
      artifacts.set(artifactId, {
        name: String(params["name"]),
        place: params["place"] as Kept["place"],
        change: 1,
      })
      return placement(params, artifactId)
    },
    "artifact.rename": (params) => {
      rename(artifactOf(params), params)
      return placement(params, params["artifactId"])
    },
    "artifact.move": (params) => {
      artifactOf(params).place = params["place"] as Kept["place"]
      return placement(params, params["artifactId"])
    },
    "artifact.get": (params) => ({
      artifact: {
        artifactId: params["artifactId"],
        version: 1,
        source: { kind: "person" },
        actor: { kind: "person", person: "you", surface: "library" },
        recordedAt: 7,
        name: artifactOf(params).name,
        digest: `sha256:${"0".repeat(64)}`,
        mimeType: "text/markdown",
        size: 1,
      },
      change: artifactOf(params).change,
    }),
  }
  const request = async (method: string, given: object) => {
    const params = given as Params
    asked.push({ method, params })
    if (weather.kind === "slow")
      await new Promise<void>((resolve) => void ports.after(1, resolve))
    const answer = answers[method]
    const gave =
      "requestId" in params
        ? once(method, params, () => answer?.(params))
        : answer?.(params)
    if (weather.kind === "malformed") return { nonsense: true }
    if (weather.kind === "lost") throw new Error("the socket closed")
    if (weather.kind === "outage")
      throw new NessaRpcError("library_storage_unavailable", "No.")
    return gave
  }
  const connect = async (): Promise<LibraryClient> => {
    if (weather.kind === "offline") throw new Error("not connected")
    if (weather.kind === "refused") throw new CloudRefused(weather.refusal)
    if (weather.kind === "absent") return {}
    return {
      library: createLibraryApi({ request }),
      artifacts: createArtifactsApi({ request }),
    }
  }
  return {
    asked,
    artifacts,
    folders,
    connect,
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
    changes: [],
    after: here.after,
  })

partContract<FolderChange>("the gateway's folders", (): PartWorld<FolderChange> => {
  const gateway = scriptedGateway()
  const part = foldersOf(gateway)
  return {
    part,
    read: part.folders,
    change: { kind: "rename", folder: ref(1), name: "Trips" },
    other: { kind: "create", gatewayId: "local", name: "New folder" },
    setWeather: gateway.setWeather,
    passTime: gateway.passTime,
    changeElsewhere: async () => {
      await gateway.request("folder.delete", { requestId: "elsewhere", folderId: id(1) })
    },
  }
})

describe("the gateway's folders", () => {
  it("[LIBACT-011|test|every-folder-once] reads every page, and gives a folder inside another the project of the outer one", async () => {
    const gateway = scriptedGateway(120)
    gateway.folders.set(id(1), {
      name: "Outer",
      place: { channelId: project },
      change: 1,
    })
    gateway.folders.set(id(2), { name: "In", place: { folderId: id(1) }, change: 1 })
    gateway.folders.set(id(3), { name: "Deep", place: { folderId: id(2) }, change: 1 })
    const all = await foldersOf(gateway).folders()
    expect(all).toHaveLength(120)
    expect(all[0]).toMatchObject({ ...ref(1), name: "Outer", channelId: project })
    expect(all.slice(1, 3).map((each) => each.channelId)).toEqual([project, project])
    expect(all[3]?.channelId).toBeUndefined()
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

  it("[LIBACT-011|test|renamed-since] a name typed over another window's is refused, and the next read takes it", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    await part.folders()
    await gateway.request("folder.rename", {
      requestId: "elsewhere",
      folderId: id(1),
      expectedChange: 1,
      name: "Theirs",
    })
    const mine = { kind: "rename", folder: ref(1), name: "Mine" } as const
    expect(await refusalFrom(part.change("one", mine))).toEqual({ kind: "changed_since" })
    await part.folders()
    await part.change("two", mine)
    expect((await part.folders())[0]?.name).toBe("Mine")
  })

  it("[LIBACT-011|test|answer-lost-then-read] a rename sent again after a read is still the same request", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    await part.folders()
    const change = { kind: "rename", folder: ref(1), name: "Trips" } as const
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
    const move = { kind: "move", artifact: artifact(900) } as const
    await part.change("one", { ...move, to: ref(1) })
    await part.change("two", { ...move, to: null, channelId: project })
    await part.change("three", { ...move, to: null })
    const places = gateway.asked.map(({ params }) => params["place"])
    expect(places).toEqual([{ folderId: id(1) }, { channelId: project }, {}])
    const away = { ...move, to: ref(1, "box") }
    expect(await refusalFrom(part.change("four", away))).toEqual({ kind: "not_allowed" })
  })

  it("[LIBACT-010|test|new-artifact-where-it-was-made] makes one artifact for one press and gives what opening it needs", async () => {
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
      change: 1,
    })
    expect(gateway.artifacts.size).toBe(2)
  })

  it("[LIBACT-010|test|renamed-since] names an artifact only as the person saw it", async () => {
    const gateway = scriptedGateway()
    const part = foldersOf(gateway)
    const change = {
      kind: "renameArtifact",
      artifact: artifact(900),
      name: "trip.md",
    } as const
    expect(await refusalFrom(part.change("one", { ...change, expected: 3 }))).toEqual({
      kind: "changed_since",
    })
    await part.change("two", { ...change, expected: 4 })
    expect(gateway.artifacts.get(id(900))?.name).toBe("trip.md")
  })

  it("[LIBACT-011|test|told-only-of-changes] looks again while followed, and tells only when something changed", async () => {
    const gateway = scriptedGateway()
    const after = vi.fn(gateway.after)
    const part = gatewayFolders({
      gatewayIds: () => ["local"],
      clientOf: gateway.connect,
      changes: [],
      after,
    })
    await part.folders()
    const changed = vi.fn()
    const stop = part.follow(changed)
    expect(after).toHaveBeenCalledWith(cloudChangesMs, expect.any(Function))
    gateway.passTime()
    await vi.waitFor(() => expect(gateway.asked).toHaveLength(2))
    expect(changed).not.toHaveBeenCalled()
    stop()
    gateway.passTime()
    expect(gateway.asked).toHaveLength(2)
  })

  it("[LIBACT-011|test|loads-when-used] is loaded once by the first question", async () => {
    const load = vi.fn(async () => foldersOf(scriptedGateway()))
    const part = foldersWhenUsed(load)
    const changed = vi.fn()
    part.follow(changed)
    expect(load).not.toHaveBeenCalled()
    await Promise.all([part.folders(), part.folders()])
    await part.change("one", { kind: "create", gatewayId: "local", name: "New" })
    expect(load).toHaveBeenCalledTimes(1)
    expect(changed).toHaveBeenCalledTimes(1)
  })
})
