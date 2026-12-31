import { expect, it, vi } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { answeringClient, losing } from "@nessa/client/testing"
import { refusalFrom } from "../../testing/part-contract"
import { gatewayCloudDevices } from "./cloud-devices"
import { announcement } from "./follow"

const id = (letter: string) => `device_${letter.repeat(32)}`
const row = (deviceId: string, thisDevice = false) => ({
  deviceId: id(deviceId),
  name: deviceId,
  kind: "computer" as const,
  thisDevice,
  signedInAtMs: 7,
})
const over = (
  answers: Parameters<typeof answeringClient>[0],
  signOuts = announcement(),
) => {
  const client = answeringClient(answers)
  const devices = gatewayCloudDevices({
    connected: async () => client.calls,
    signOuts,
    changes: [],
  })
  return { devices, asked: client.asked }
}

it("[NDEV-082|test|window-every-page] reads every page once, each device once", async () => {
  const { devices, asked } = over({
    "cloudDevices.list": ({ after }) =>
      after === undefined
        ? { items: [row("a", true), row("b")], next: "more" }
        : { items: [row("b"), row("c")] },
  })
  expect(await devices.devices()).toEqual(
    ["a", "b", "c"].map((deviceId) => ({
      deviceId: id(deviceId),
      name: deviceId,
      kind: "computer",
      here: deviceId === "a",
      signedInAt: 7,
    })),
  )
  expect(asked).toHaveLength(2)
})

it("[NDEV-070|test|window-signs-out] signs one device out with the id of the press", async () => {
  const { devices, asked } = over({
    "cloudDevices.signOut": ({ requestId, deviceId }) => ({ requestId, deviceId }),
  })
  await devices.change("press-1", { kind: "sign_out", deviceId: id("b") })
  expect(asked).toMatchObject([
    {
      method: "cloudDevices.signOut",
      params: { deviceId: id("b"), requestId: "press-1" },
    },
  ])
})

it("[NDEV-083|test|every-list-hears] a sign-out in one list is read again in every other, also when its answer was lost", async () => {
  const signOuts = announcement()
  const { devices: notice } = over({}, signOuts)
  const heard = vi.fn()
  const stop = notice.follow(heard)
  const answers = [
    ({ requestId, deviceId }: { requestId: string; deviceId: string }) => ({
      requestId,
      deviceId,
    }),
    () => {
      throw losing()
    },
  ]
  for (const answer of answers) {
    const { devices: settings } = over({ "cloudDevices.signOut": answer }, signOuts)
    await settings
      .change("press-1", { kind: "sign_out", deviceId: id("b") })
      .catch(() => {})
  }
  expect(heard).toHaveBeenCalledTimes(2)
  stop()
  signOuts.tell()
  expect(heard).toHaveBeenCalledTimes(2)
})

it.each([
  ["vault_locked", "locked"],
  ["cloud_not_set_up", "not_available"],
  ["not_supported", "not_available"],
  ["cloud_not_connected", "signed_out"],
  ["cloud_unreachable", "unavailable"],
  ["not_allowed", "not_your_account"],
  ["busy", "unavailable"],
])("[NDEV-080|test|window-refusals] %s is told as %s", async (code, kind) => {
  const { devices } = over({
    "cloudDevices.list": () => {
      throw new NessaRpcError(code, "No.", {})
    },
  })
  expect((await refusalFrom(devices.devices())).kind).toBe(kind)
})
