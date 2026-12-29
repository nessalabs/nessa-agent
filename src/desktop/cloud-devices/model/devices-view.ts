import {
  runOf,
  type CloudDevice,
  type CloudRefusal,
  type DeviceSignOut,
  type HeldChange,
} from "../../cloud"

export interface NamedDevice extends CloudDevice {
  readonly label: string
}

export interface HeardDevices {
  readonly value: readonly CloudDevice[] | undefined
  readonly refusal: CloudRefusal | undefined
}

interface Said {
  readonly alert?: string | undefined
  readonly runId?: string | undefined
}

export type DevicesView =
  | { readonly kind: "reading" }
  | ({ readonly kind: "unread" } & Said)
  | ({ readonly kind: "list"; readonly devices: readonly NamedDevice[] } & Said)
  | ({
      readonly kind: "sign_out"
      readonly device: NamedDevice
      readonly busy: boolean
      readonly again: "change" | "read" | undefined
    } & Said)

export function devicesView(
  { value, refusal }: HeardDevices,
  change: HeldChange<DeviceSignOut>,
  leaving: NamedDevice | undefined,
): DevicesView {
  if (value === undefined)
    return refusal ? { kind: "unread", ...said(refusal) } : { kind: "reading" }
  const devices = named(value)
  const listed = devices.find(({ deviceId }) => deviceId === leaving?.deviceId)
  const about =
    change.kind !== "none" && change.change.deviceId === leaving?.deviceId
      ? change
      : undefined
  const isUnderway = about?.kind === "sending" || about?.kind === "confirming"
  if (leaving && (listed || isUnderway)) {
    const device = listed ?? leaving
    if (about?.kind === "confirming" && refusal)
      return { kind: "sign_out", device, busy: false, again: "read", ...said(refusal) }
    if (about?.kind === "unsure" || about?.kind === "refused")
      return {
        kind: "sign_out",
        device,
        busy: false,
        again: about.kind === "unsure" ? "change" : undefined,
        ...said(about.refusal),
      }
    return { kind: "sign_out", device, busy: isUnderway, again: undefined }
  }
  return {
    kind: "list",
    devices: [...devices].sort((one, other) => +other.here - +one.here),
    ...(refusal ? said(refusal) : {}),
  }
}

export function named(devices: readonly CloudDevice[]): readonly NamedDevice[] {
  const same = (one: CloudDevice, other: CloudDevice) =>
    one.name.trim().toLowerCase() === other.name.trim().toLowerCase()
  return devices.map((each) => ({
    ...each,
    label: devices.some((other) => other !== each && same(other, each))
      ? `${each.name} (${each.deviceId.slice(-4)})`
      : each.name,
  }))
}

function said(refusal: CloudRefusal): Said {
  return { alert: refusalText(refusal), runId: runOf(refusal) }
}

function refusalText({ kind }: CloudRefusal): string {
  switch (kind) {
    case "offline":
      return "You’re offline."
    case "signed_out":
      return "Your Nessa Cloud session expired. Sign in again."
    case "locked":
      return "Nessa is locked."
    case "paused":
      return "Your Nessa Cloud account is paused."
    case "not_available":
      return "Nessa Cloud can’t do this yet."
    case "not_your_account":
      return "Only the person who signed in here can change this."
    case "unanswered":
    case "malformed":
    case "unavailable":
      return "Nessa Cloud didn’t answer."
    default:
      return "Nessa Cloud didn’t allow that."
  }
}
