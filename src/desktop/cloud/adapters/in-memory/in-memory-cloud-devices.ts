import type { CloudDevicesSource } from "../../application/ports"
import type { CloudDevice, DeviceSignOut } from "../../model/cloud-device"
import { CloudRefused } from "../../model/refusal"
import { standIn, type StandInPorts } from "./stand-in"

export function inMemoryCloudDevices(
  seed: readonly CloudDevice[],
  ports: StandInPorts,
): CloudDevicesSource {
  let devices = seed
  const part = standIn<DeviceSignOut>(ports, ({ deviceId }) => {
    if (devices.some((each) => each.here && each.deviceId === deviceId))
      throw new CloudRefused({ kind: "not_allowed" })
    devices = devices.filter((each) => each.deviceId !== deviceId)
  })
  return {
    devices: () => part.answer(() => devices),
    change: part.change,
    follow: part.follow,
  }
}
