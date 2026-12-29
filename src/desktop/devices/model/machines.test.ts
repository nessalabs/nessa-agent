import { expect, it } from "vitest"
import type { GatewaySnapshot } from "../../workspace"
import type { DeviceMachine } from "./devices"
import { machinesOf, readAgain } from "./machines"

const GB = 1024 ** 3
const read: DeviceMachine = {
  hostname: "studio",
  os: "macos",
  osVersion: "26.1",
  arch: "aarch64",
  cpus: 8,
  cpuPermille: 240,
  memoryTotalBytes: 64 * GB,
  memoryUsedBytes: 21 * GB,
  diskTotalBytes: 1024 * GB,
  diskUsedBytes: 312 * GB,
}

const answered = { machine: read, answered: true }

const at = (gatewayId: string, over: Partial<GatewaySnapshot> = {}): GatewaySnapshot => ({
  gatewayId,
  label: gatewayId,
  url: "wss://example.test",
  isLocal: false,
  status: "connected",
  updatedAtMs: 0,
  ...over,
})

const box = at("devbox", { sshHost: { alias: "devbox", registrationId: "r" } })
const cloud = at("cloud", { cloudBox: { boxId: "b", cloud: "boat" } })
const local = at("local", { label: "This Mac", isLocal: true })
const team = at("acme", { isOrganization: true })

it("[DEVICELIST-002|test|machines-not-teams] lists this Mac first, then every other machine, and no team", () => {
  expect(
    machinesOf([box, team, cloud, local], new Map([["local", answered]])).map(
      ({ gatewayId, name, kind }) => [gatewayId, name, kind],
    ),
  ).toEqual([
    ["local", "studio", "This Mac"],
    ["devbox", "devbox", "Over SSH"],
    ["cloud", "cloud", "Boat"],
  ])
})

it("[DEVICELIST-002|test|numbers-only-while-connected] shows a machine's numbers only while it is connected and read", () => {
  const reads = new Map([["devbox", answered]])
  expect(machinesOf([box], reads)[0]).toMatchObject({
    status: "online",
    load: { cpu: { value: "24%" }, memory: { value: "21 GB" }, disk: { of: "of 1 TB" } },
  })
  expect(machinesOf([box], new Map())[0]).not.toHaveProperty("load")
  for (const [status, dot] of [
    ["disconnected", "offline"],
    ["refused", "offline"],
    ["auth-refused", "offline"],
    ["connecting", "waiting"],
    ["reconnecting", "waiting"],
    ["waking", "waiting"],
  ] as const) {
    const [machine] = machinesOf([{ ...box, status }], reads)
    expect(machine).not.toHaveProperty("load")
    expect(machine?.status).toBe(dot)
    expect(machine?.said).toBeTruthy()
  }
})

it("[DEVICELIST-002|test|a-silent-machine-is-said] keeps the name of a machine that stops answering, says so, and shows no old numbers", () => {
  const silent = readAgain(answered, { ok: false })
  const [machine] = machinesOf([local], new Map([["local", silent]]))
  expect(machine).toMatchObject({
    name: "studio",
    status: "offline",
    said: "Not answering",
  })
  expect(machine).not.toHaveProperty("load")
  expect(readAgain(silent, { ok: true, value: read })).toEqual(answered)
})
