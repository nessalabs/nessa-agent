import type { ReplyStyles } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import {
  decisionEnvironments,
  registryEnvironments,
  replyEnvironments,
} from "../adapters/environment-settings-gateway"
import {
  inMemoryEnvironmentSettings,
  type EnvironmentFault,
} from "../adapters/in-memory-environment-settings"
import type { EasyChoiceSettings } from "../adapters/decision-settings-gateway"
import type { Environment } from "../model/environment-reach"
import { missedBy, readField, unreadIn } from "../model/environment-values"
import {
  createEnvironmentValues,
  type EnvironmentList,
  type EnvironmentSettings,
} from "./environment-settings"

const start: EasyChoiceSettings = {
  easyChoices: "you",
  easyAfterSeconds: 300,
  screen: true,
  rev: 1,
}

interface Subject {
  readonly settings: EnvironmentSettings<EasyChoiceSettings>
  kept(id: string): EasyChoiceSettings | undefined
  fault(id: string, fault: EnvironmentFault | undefined): void
  release(): void
}

function standIn(): Subject {
  const settings = inMemoryEnvironmentSettings({ local: start, box: start })
  return {
    settings,
    kept: settings.kept,
    fault: settings.fault,
    release: settings.release,
  }
}

function overGateways(): Subject {
  const server = inMemoryEnvironmentSettings({ local: start, box: start })
  const settings = decisionEnvironments((id) => ({
    read: () => server.read(id),
    set: (next) => server.change(id, next),
  }))
  return { settings, kept: server.kept, fault: server.fault, release: server.release }
}

const settle = async () => {
  for (let turn = 0; turn < 20; turn++) await Promise.resolve()
}

describe.each([
  ["the stand-in", standIn],
  ["the gateway adapter", overGateways],
])("EnvironmentSettings over %s", (_, make) => {
  it("reads what is kept and changes only the fields it is given, in one environment", async () => {
    const { settings, kept } = make()
    expect(await settings.read("box")).toEqual(start)
    expect(await settings.change("box", { easyChoices: "wait" })).toEqual({
      ...start,
      easyChoices: "wait",
    })
    expect(kept("box")).toEqual({ ...start, easyChoices: "wait" })
    expect(kept("local")).toEqual(start)
  })

  it.each(["refused", "malformed"] as const)(
    "rejects when %s, and keeps nothing",
    async (fault) => {
      const { settings, kept, fault: set } = make()
      set("box", fault)
      await expect(settings.read("box")).rejects.toThrow()
      await expect(settings.change("box", { easyChoices: "wait" })).rejects.toThrow()
      expect(kept("box")).toEqual(start)
    },
  )

  it("rejects for an environment that is absent", async () => {
    const { settings } = make()
    await expect(settings.read("gone")).rejects.toThrow()
    await expect(settings.change("gone", { easyChoices: "wait" })).rejects.toThrow()
  })

  it("answers late when slow, and other environments are not held up", async () => {
    const { settings, fault, release } = make()
    fault("box", "slow")
    let answered = false
    const late = settings.read("box").then((value) => {
      answered = true
      return value
    })
    expect(await settings.read("local")).toEqual(start)
    await settle()
    expect(answered).toBe(false)
    release()
    expect(await late).toEqual(start)
  })
})

it("the reply style adapter reads an unset role as plain and saves each role given", async () => {
  let nessa: ReplyStyles["nessa"] = {}
  const read = (): ReplyStyles => ({
    nessa,
    effective: { coordinator: { mode: "plain" }, session: { mode: "plain" } },
  })
  const settings = replyEnvironments(() => ({
    read: async () => read(),
    set: async (role, choice) => {
      nessa = { ...nessa, [role]: choice }
      return read()
    },
  }))
  expect(await settings.read("local")).toEqual({
    coordinator: { mode: "plain" },
    session: { mode: "plain" },
  })
  expect(await settings.change("local", { session: { mode: "off" } })).toEqual({
    coordinator: { mode: "plain" },
    session: { mode: "off" },
  })
})

it("the registry's gateways are the environments, online when Settings can read them", () => {
  const gateway = (gatewayId: string, status: "connected" | "closed") => ({
    gatewayId,
    label: gatewayId,
    url: "ws://127.0.0.1",
    isLocal: gatewayId === "local",
    status,
    updatedAtMs: 0,
  })
  const gateways = [
    gateway("local", "closed"),
    gateway("org:acme", "connected"),
    gateway("box", "closed"),
  ]
  const list = registryEnvironments({
    list: () => gateways,
    organizations: () => [gateways[1]],
    subscribe: () => () => {},
  } as unknown as Parameters<typeof registryEnvironments>[0])
  expect(list.list()).toEqual([
    { id: "local", name: "local", online: true, keepsPeople: true },
    { id: "org:acme", name: "org:acme", online: true, keepsPeople: true },
    { id: "box", name: "box", online: false, keepsPeople: false },
  ])
})

function environments(...offline: string[]) {
  const listeners = new Set<() => void>()
  let down = new Set(offline)
  const list = (): Environment[] =>
    ["local", "box"].map((id) => ({
      id,
      name: id,
      online: !down.has(id),
      keepsPeople: id === "local",
    }))
  return {
    list,
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    offline(...ids: string[]) {
      down = new Set(ids)
      for (const listener of listeners) listener()
    },
  } satisfies EnvironmentList & { offline(...ids: string[]): void }
}

const both = ["local", "box"]

describe("changes to every environment", () => {
  it("[SETENV-004|test|offline-is-named] saves where it can and names the one that was offline, without sending it later", async () => {
    const { settings, kept } = standIn()
    const list = environments("box")
    const values = createEnvironmentValues({ settings, environments: list })
    await settle()
    expect(await values.change(both, { easyChoices: "wait" })).toBe(true)
    expect(kept("local")?.easyChoices).toBe("wait")
    expect(missedBy(values.records(), undefined, "easyChoices")).toEqual(["box"])
    list.offline()
    await settle()
    expect(kept("box")).toEqual(start)
    expect(missedBy(values.records(), undefined, "easyChoices")).toEqual(["box"])
    expect(readField(values.records(), undefined, "easyChoices", "local")).toEqual({
      kind: "different",
      ids: ["box"],
    })
  })

  it("[SETENV-004|test|failed-save-is-named] names the one whose save was refused and shows what it holds", async () => {
    const { settings, fault } = standIn()
    const values = createEnvironmentValues({ settings, environments: environments() })
    await settle()
    fault("box", "refused")
    const kept = values.change(both, { easyChoices: "wait" })
    fault("box", "refused")
    expect(await kept).toBe(true)
    await settle()
    expect(missedBy(values.records(), undefined, "easyChoices")).toEqual(["box"])
    expect(unreadIn(values.records(), undefined)).toEqual(["box"])
    fault("box", undefined)
    values.readAgain()
    await settle()
    expect(unreadIn(values.records(), undefined)).toEqual([])
    expect(missedBy(values.records(), undefined, "easyChoices")).toEqual(["box"])
  })

  it("[SETENV-004|test|back-with-the-value-clears] stops naming an environment that comes back holding the value", async () => {
    const { settings } = standIn()
    const list = environments("box")
    const values = createEnvironmentValues({ settings, environments: list })
    await settle()
    await values.change(both, { easyChoices: "wait" })
    await settings.change("box", { easyChoices: "wait" })
    list.offline()
    await settle()
    expect(missedBy(values.records(), undefined, "easyChoices")).toEqual([])
  })

  it("answers false when no environment kept the change, and says when each has answered", async () => {
    const { settings, fault } = standIn()
    let answers = 0
    const values = createEnvironmentValues({
      settings,
      environments: environments(),
    })
    await settle()
    fault("local", "refused")
    fault("box", "malformed")
    expect(await values.change(both, { easyChoices: "wait" }, () => answers++)).toBe(
      false,
    )
    await settle()
    expect(answers).toBe(2)
  })

  it("follows no environment after it is closed", async () => {
    const { settings } = standIn()
    const list = environments()
    const values = createEnvironmentValues({ settings, environments: list })
    await settle()
    values.close()
    list.offline("box")
    expect(values.records().get("box")?.online).toBe(true)
  })
})
