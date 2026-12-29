import type { CloudDevice } from "../../cloud"

export type SignIn = Pick<CloudDevice, "signedInAt" | "deviceId">

export const noSignIn: SignIn = { signedInAt: 0, deviceId: "" }

const inOrder = (one: SignIn, other: SignIn) =>
  one.signedInAt - other.signedInAt ||
  Number(one.deviceId > other.deviceId) - Number(one.deviceId < other.deviceId)

export function newSignIn<Device extends CloudDevice>(
  devices: readonly Device[],
  lastSeen: SignIn,
): Device | undefined {
  const here = devices.find((each) => each.here)
  if (!here) return undefined
  return devices
    .filter(
      (each) =>
        !each.here && each.signedInAt >= here.signedInAt && inOrder(each, lastSeen) > 0,
    )
    .sort(inOrder)[0]
}
