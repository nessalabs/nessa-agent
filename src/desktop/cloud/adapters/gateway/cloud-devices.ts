import {
  CloudDeviceErrorCode,
  failedRun,
  refusalAmong,
  refusalCode,
  type ClientGroups,
} from "@nessa/client/internal"
import type { CloudDevicesSource } from "../../application/ports"
import type { CloudDevice } from "../../model/cloud-device"
import { CloudRefused, inRun, type CloudRefusal } from "../../model/refusal"
import type { Announcement, Follow } from "./follow"

const mostPages = 20

export function gatewayCloudDevices({
  connected,
  signOuts,
  changes,
}: {
  connected: () => Promise<Pick<ClientGroups, "cloud">>
  signOuts: Announcement
  changes: readonly Follow[]
}): CloudDevicesSource {
  const ask = async <T>(run: (cloud: ClientGroups["cloud"]) => Promise<T>) => {
    try {
      return await run((await connected()).cloud)
    } catch (cause) {
      throw cause instanceof CloudRefused ? cause : new CloudRefused(refusalFrom(cause))
    }
  }
  return {
    devices: () => ask(everyDevice),
    change: (requestId, { deviceId }) =>
      ask(async (cloud) => {
        await cloud.signOutDevice({ deviceId }, { requestId })
      }).finally(signOuts.tell),
    follow: (changed) => {
      const stops = [signOuts.follow, ...changes].map((follow) => follow(changed))
      return () => stops.forEach((stop) => stop())
    },
  }
}

async function everyDevice(
  cloud: ClientGroups["cloud"],
): Promise<readonly CloudDevice[]> {
  const found = new Map<string, CloudDevice>()
  let after: string | undefined
  for (let page = 0; page < mostPages; page += 1) {
    const { items, next } = await cloud.listDevices(after === undefined ? {} : { after })
    for (const { deviceId, name, kind, thisDevice, signedInAtMs } of items)
      found.set(deviceId, {
        deviceId,
        name,
        kind,
        here: thisDevice,
        signedInAt: signedInAtMs,
      })
    if (next === undefined) break
    after = next
  }
  return [...found.values()]
}

const deviceRefusal = refusalAmong(CloudDeviceErrorCode)

const refusals: Readonly<Record<CloudDeviceErrorCode, CloudRefusal>> = {
  [CloudDeviceErrorCode.VaultLocked]: { kind: "locked" },
  [CloudDeviceErrorCode.CloudNotSetUp]: { kind: "not_available" },
  [CloudDeviceErrorCode.CloudNotConnected]: { kind: "signed_out" },
  [CloudDeviceErrorCode.CloudUnreachable]: { kind: "unavailable" },
  [CloudDeviceErrorCode.Unavailable]: { kind: "unavailable" },
  [CloudDeviceErrorCode.AuditUnavailable]: { kind: "unavailable" },
}

const beforeTheDevices: ReadonlyMap<string | undefined, CloudRefusal> = new Map([
  ["not_allowed", { kind: "not_your_account" }],
  ["not_supported", { kind: "not_available" }],
  ["invalid_request", { kind: "not_allowed" }],
  ["busy", { kind: "unavailable" }],
])

function refusalFrom(cause: unknown): CloudRefusal {
  const code = deviceRefusal(cause)
  const refusal: CloudRefusal =
    code === undefined
      ? (beforeTheDevices.get(refusalCode(cause)) ?? { kind: "unanswered" })
      : refusals[code]
  return inRun(refusal, failedRun(cause))
}
