import { expect, it, vi } from "vitest"

const host = vi.hoisted(() => ({
  kept: [] as string[],
  placed: [] as string[],
  keptBy: [] as (string | undefined)[],
  running: [] as string[],
  did: [] as string[],
  granted: ["localCode"],
  breaks: false,
  opening: undefined as Promise<void> | undefined,
  stopping: undefined as Promise<void> | undefined,
}))
vi.mock("../../../host", () => ({
  runningInstalledApps: async () => host.running,
  installedAppGrants: async () => ({ requested: ["localCode"], granted: host.granted }),
  stopInstalledApp: async () => {
    host.did.push("stop")
    host.running = []
    await host.stopping
  },
  openInstalledApp: async () => {
    await host.opening
    if (host.breaks) throw new Error("no host")
    host.did.push("open")
    host.running = ["notes"]
  },
  placeInstalledApp: async (_appId: string, _pkg: unknown, digest: string) => {
    host.placed.push(digest)
  },
  handInstalledAppCredential: async (_appId: string, credential: string) => {
    host.kept.push(credential)
    host.keptBy.push(host.running.length ? "running" : host.placed.at(-1))
  },
}))

import {
  NessaRpcError,
  type PluginsIssueCredentialResult,
  type CheckedAppPackage,
} from "@nessa/client/internal"
import {
  handAppCredential,
  openStandaloneApp,
  replaceAppCredential,
  stopStandaloneApp,
} from "./open-standalone-app"

it("[PLUGIN-019|test|off-ends-its-reach] keeps the newest sign-in when two are asked for at once", async () => {
  const answers: ((issued: string) => void)[] = []
  const gateway = {
    issueCredential: vi.fn(
      () =>
        new Promise<PluginsIssueCredentialResult>((resolve) =>
          answers.push((credential) =>
            resolve({ credential } as PluginsIssueCredentialResult),
          ),
        ),
    ),
  }
  const pkg = { manifest: "", assets: [] }
  const hand = () => handAppCredential(gateway, "notes", pkg, "d", () => "r")
  const both = [hand(), hand()]
  await vi.waitFor(() => expect(answers).toHaveLength(1))
  expect(gateway.issueCredential).toHaveBeenCalledTimes(1)
  answers[0]?.("first")
  await vi.waitFor(() => expect(answers).toHaveLength(2))
  answers[1]?.("second")
  await Promise.all(both)
  expect(host.kept).toEqual(["first", "second"])
})

it("[PLUGIN-019|test|on-again-gives-it-back] restarts a running plugin with its new sign-in, and issues none where its program may not run", async () => {
  host.kept.length = 0
  host.running = ["notes"]
  const gateway = {
    read: async () =>
      ({
        package: {},
        review: { digest: "d", server: {}, requestedCapabilities: ["sessions.change"] },
      }) as unknown as CheckedAppPackage,
    issueCredential: vi.fn(
      async () => ({ credential: "again" }) as PluginsIssueCredentialResult,
    ),
  }
  await replaceAppCredential(gateway, "notes", () => "r")
  expect(host.kept).toEqual(["again"])
  expect(host.did).toEqual(["stop", "open"])
  host.breaks = true
  const broken = await replaceAppCredential(gateway, "notes", () => "r")
  expect(broken).toBe(false)
  host.running = []
  host.breaks = false
  host.did.length = 0
  const mended = await replaceAppCredential(gateway, "notes", () => "r")
  expect(mended).toBe(true)
  expect(host.did).toEqual(["open"])
  host.granted = []
  await replaceAppCredential(gateway, "notes", () => "r")
  expect(gateway.issueCredential).toHaveBeenCalledTimes(3)
})

it("[LENT-013|test|turned-off] signs a plugin that only lends tools in again once its right is back", async () => {
  host.granted = []
  host.did.length = 0
  const read = async () =>
    ({
      package: {},
      review: { pluginId: "notes", digest: "d", tools: [{ everywhere: true }] },
    }) as unknown as CheckedAppPackage
  const issueCredential = vi.fn(
    async () => ({ credential: "lent" }) as PluginsIssueCredentialResult,
  )
  const lends = { read, issueCredential }
  expect(await replaceAppCredential(lends, "notes", () => "r")).toBe(true)
  expect(issueCredential).toHaveBeenCalledWith("notes", "r", "d")
  expect(host.did).toEqual([])
  issueCredential.mockRejectedValueOnce(new Error("no gateway"))
  expect(await replaceAppCredential(lends, "notes", () => "r")).toBe(false)
})

function runningPlugin() {
  host.kept.length = 0
  host.did.length = 0
  host.running = ["notes"]
  host.granted = ["localCode"]
  host.breaks = false
  const gateway = {
    read: async () =>
      ({
        package: {},
        review: { digest: "d", server: {}, requestedCapabilities: ["sessions.change"] },
      }) as unknown as CheckedAppPackage,
    issueCredential: vi.fn(
      async () => ({ credential: "next" }) as PluginsIssueCredentialResult,
    ),
  }
  return { gateway, replace: () => replaceAppCredential(gateway, "notes", () => "r") }
}

it.each([
  ["another sign-in follows", undefined],
  ["the last permission went off", "plugin_requests_nothing"],
])(
  "[PLUGIN-019|test|on-again-gives-it-back] opens a plugin again that a change stopped and could not open, when %s",
  async (_when, refusal) => {
    const { gateway, replace } = runningPlugin()
    let failOpening = () => {}
    host.opening = new Promise((_resolve, reject) => {
      failOpening = () => reject(new Error("no host"))
    })
    const first = replace()
    await vi.waitFor(() => expect(host.did).toEqual(["stop"]))
    if (refusal)
      gateway.issueCredential.mockRejectedValueOnce(new NessaRpcError(refusal, "none"))
    const second = replace()
    failOpening()
    expect(await first).toBe(false)
    host.opening = undefined
    expect(await second).toBe(true)
    expect(host.did).toEqual(["stop", "open"])
  },
)

it("[PLUGIN-019|test|on-again-gives-it-back] leaves a plugin stopped once the person stops it", async () => {
  const { replace } = runningPlugin()
  host.breaks = true
  expect(await replace()).toBe(false)
  await stopStandaloneApp("notes")
  host.breaks = false
  host.did.length = 0
  expect(await replace()).toBe(true)
  expect(host.did).toEqual([])
})

it.each(["stopping", "opening"] as const)(
  "[PLUGIN-019|test|on-again-gives-it-back] leaves a plugin stopped when the person stops it while a change is %s it",
  async (step) => {
    const { replace } = runningPlugin()
    let release = () => {}
    host[step] = new Promise((resolve) => (release = resolve))
    const change = replace()
    await vi.waitFor(() => expect(host.did).toEqual(["stop"]))
    const stopped = stopStandaloneApp("notes")
    expect(host.did).toEqual(["stop", "stop"])
    await new Promise((resolve) => setTimeout(resolve))
    release()
    await Promise.all([change, stopped])
    host[step] = undefined
    expect(host.running).toEqual([])
    expect(host.did.includes("open")).toBe(step === "opening")
  },
)

it("[PLUGIN-019|test|on-again-gives-it-back] opens a plugin only after a stop asked for before it", async () => {
  const { gateway, replace } = runningPlugin()
  let release = () => {}
  host.opening = new Promise((resolve) => (release = resolve))
  const change = replace()
  await vi.waitFor(() => expect(host.did).toEqual(["stop"]))
  const stopped = stopStandaloneApp("notes")
  const opened = openStandaloneApp(gateway, "notes", () => "r")
  release()
  await Promise.all([change, stopped, opened])
  host.opening = undefined
  expect(host.running).toEqual(["notes"])
  expect(host.did.at(-1)).toBe("open")
})

it("[PLUGIN-019|test|on-again-gives-it-back] asks for a sign-in for the version it read, and hands it over only once that version is in place and the old one has stopped", async () => {
  const { gateway, replace } = runningPlugin()
  host.placed.length = 0
  host.keptBy.length = 0
  expect(await replace()).toBe(true)
  expect(gateway.issueCredential).toHaveBeenCalledWith("notes", "r", "d")
  expect(host.keptBy).toEqual(["d"])
})

it("[PLUGIN-019|test|on-again-gives-it-back] leaves a plugin stopped when a change begins while the person's stop is still ending it", async () => {
  const { replace } = runningPlugin()
  let release = () => {}
  host.stopping = new Promise((resolve) => (release = resolve))
  const stopped = stopStandaloneApp("notes")
  host.running = ["notes"]
  const change = replace()
  await new Promise((resolve) => setTimeout(resolve))
  host.running = []
  release()
  await Promise.all([stopped, change])
  host.stopping = undefined
  expect(host.running).toEqual([])
})

it("[PLUGIN-019|test|on-again-gives-it-back] lets a stop that failed be tried again, and does not hold up what comes after it", async () => {
  const { replace } = runningPlugin()
  host.stopping = Promise.reject(new Error("no host"))
  await expect(stopStandaloneApp("notes")).rejects.toThrow("no host")
  host.stopping = undefined
  host.running = ["notes"]
  expect(await replace()).toBe(true)
  expect(host.running).toEqual(["notes"])
})
