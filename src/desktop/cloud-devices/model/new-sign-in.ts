import type { CloudDevice } from "../../cloud"

export function newSignIn<Device extends CloudDevice>(
  devices: readonly Device[],
  seenUntil: number,
): Device | undefined {
  const here = devices.find((each) => each.here)
  if (!here) return undefined
  const since = Math.max(here.signedInAt, seenUntil)
  return devices
    .filter((each) => !each.here && each.signedInAt > since)
    .sort((one, other) => one.signedInAt - other.signedInAt)[0]
}
