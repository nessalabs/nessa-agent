import { describe, expect, it } from "vitest"
import type { CloudDevice, DeviceSignOut } from "../../model/cloud-device"
import { partContract, refusalFrom } from "../../testing/part-contract"
import { standInWorld } from "../../testing/stand-in-world"
import { inMemoryCloudDevices } from "./in-memory-cloud-devices"

const device = (deviceId: string): CloudDevice => ({
  deviceId,
  name: deviceId,
  kind: "computer",
  here: deviceId === "here",
  signedInAt: 1,
})
const seed = ["here", "phone", "mini", "old"].map(device)
const leaves = (deviceId: string): DeviceSignOut => ({ kind: "sign_out", deviceId })

partContract<DeviceSignOut>("the devices stand-in", () => {
  const world = standInWorld()
  const part = inMemoryCloudDevices(seed, world.ports)
  return {
    ...world,
    part,
    read: part.devices,
    change: leaves("phone"),
    other: leaves("mini"),
    changeElsewhere: () => part.change("elsewhere-1", leaves("old")),
  }
})

describe("the devices stand-in", () => {
  it("[NDEV-070|test|stand-in-own-device] signs another device out, never this one", async () => {
    const devices = inMemoryCloudDevices(seed, standInWorld().ports)
    await devices.change("press-1", leaves("phone"))
    expect((await devices.devices()).map((each) => each.deviceId)).toEqual([
      "here",
      "mini",
      "old",
    ])
    expect(await refusalFrom(devices.change("press-2", leaves("here")))).toEqual({
      kind: "not_allowed",
    })
  })
})
