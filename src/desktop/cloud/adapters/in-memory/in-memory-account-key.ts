import type { AccountKeySource } from "../../application/ports"
import type {
  AccountKeyChange,
  AccountKeyStanding,
  KeyDevice,
  NessaHelp,
} from "../../model/account-key"
import { CloudRefused } from "../../model/refusal"
import { standIn, type StandInPorts } from "./stand-in"

export const sampleRecoveryCode = "7KQM-4TXD-91RA-VH3E"
export const sampleNumber = "418207"
export const askLasts = 10 * 60_000
export const otherDeviceTakes = 2_000

export const thisComputer: KeyDevice = {
  deviceId: "here",
  name: "MacBook Pro",
  kind: "computer",
  here: true,
  opens: true,
  signedIn: true,
}

const opened: Extract<AccountKeyStanding, { kind: "open" }> = {
  kind: "open",
  servers: "only_me",
  requests: [],
}

function refuse(
  kind:
    | "not_allowed"
    | "gone"
    | "wrong_code"
    | "locked"
    | "recovery_code_missing"
    | "changed_since"
    | "unavailable",
): never {
  throw new CloudRefused({ kind })
}

function asOf(standing: AccountKeyStanding, now: number): AccountKeyStanding {
  if (standing.kind === "waiting" && now >= standing.until)
    return {
      kind: "locked",
      version: standing.version,
      devices: standing.devices,
      ...helpOf(standing),
    }
  return standing.kind === "open"
    ? { ...standing, requests: standing.requests.filter(({ until }) => now < until) }
    : standing
}

function nextFromOtherDevice(standing: AccountKeyStanding): AccountKeyStanding {
  if (standing.kind !== "waiting") return standing
  if (standing.number === undefined) return { ...standing, number: sampleNumber }
  return { ...opened, ...helpOf(standing) }
}

function step(
  standing: AccountKeyStanding,
  change: AccountKeyChange,
  now: number,
  requestId: string,
): AccountKeyStanding {
  switch (change.kind) {
    case "create":
      if (standing.kind !== "none") return refuse("not_allowed")
      if (change.nessaHelps && standing.nessaHelps === undefined)
        return refuse("changed_since")
      return { ...opened, ...helpOf(standing, change.nessaHelps === true) }
    case "open_with_nessa":
      return (standing.kind === "locked" || standing.kind === "waiting") &&
        standing.nessaHelps
        ? { ...opened, nessaHelps: true }
        : refuse("changed_since")
    case "ask_devices":
      return standing.kind === "locked"
        ? {
            kind: "waiting",
            version: standing.version,
            requestId,
            devices: standing.devices,
            confirmed: false,
            until: now + askLasts,
            ...helpOf(standing),
          }
        : refuse("not_allowed")
    case "confirm":
      if (standing.kind !== "waiting" || standing.requestId !== change.requestId)
        return refuse("gone")
      return change.number === standing.number
        ? { ...standing, confirmed: true }
        : refuse("wrong_code")
    case "stop_asking":
      return standing.kind === "waiting"
        ? {
            kind: "locked",
            version: standing.version,
            devices: standing.devices,
            ...helpOf(standing),
          }
        : refuse("not_allowed")
    case "use_recovery_code":
      if (standing.kind === "none" || standing.kind === "open")
        return refuse("not_allowed")
      return isSampleCode(change.code)
        ? { ...opened, ...(standing.kind === "replaced" ? {} : helpOf(standing)) }
        : refuse("wrong_code")
    case "start_over":
      if (standing.kind !== "locked" && standing.kind !== "waiting")
        return refuse("not_allowed")
      return standing.version === change.version
        ? { ...opened, ...helpOf(standing, false) }
        : refuse("changed_since")
    case "accept_replaced":
      if (standing.kind !== "replaced") return refuse("not_allowed")
      return standing.version === change.version ? opened : refuse("unavailable")
    default:
      if (standing.kind === "replaced") return refuse("changed_since")
      return standing.kind === "open" ? whileOpen(standing, change) : refuse("locked")
  }
}

function helpOf({ nessaHelps }: NessaHelp, now = nessaHelps): NessaHelp {
  return nessaHelps === undefined || now === undefined ? {} : { nessaHelps: now }
}

function isSampleCode(typed: string): boolean {
  return typed.trim().toUpperCase() === sampleRecoveryCode
}

function whileOpen(
  standing: Extract<AccountKeyStanding, { kind: "open" }>,
  change: Exclude<
    AccountKeyChange,
    {
      kind:
        | "create"
        | "open_with_nessa"
        | "ask_devices"
        | "confirm"
        | "stop_asking"
        | "use_recovery_code"
        | "start_over"
        | "accept_replaced"
    }
  >,
): AccountKeyStanding {
  switch (change.kind) {
    case "approve":
    case "turn_away": {
      const asked = standing.requests.find((each) => each.requestId === change.requestId)
      if (!asked) return refuse("gone")
      if (change.kind === "approve" && change.number !== asked.number)
        return refuse("wrong_code")
      return {
        ...standing,
        requests: standing.requests.filter((each) => each !== asked),
      }
    }
    case "let_servers_unlock":
      return { ...standing, servers: "servers" }
    case "let_nessa_help":
      return standing.nessaHelps === undefined
        ? refuse("changed_since")
        : { ...standing, nessaHelps: true }
    case "stop_nessa_help":
      return { ...standing, ...helpOf(standing, false) }
    case "stop_servers":
      return standing.servers === "servers"
        ? { ...standing, servers: "changing", ...helpOf(standing, false) }
        : standing
    case "replace_code": {
      const { codeWaits, ...inPlace } = standing
      if (!codeWaits) return standing
      return change.old === "lost" || isSampleCode(change.old.typed)
        ? inPlace
        : refuse("wrong_code")
    }
    case "remove_device":
      return { ...standing, ...helpOf(standing, false) }
    case "sign_out_device":
      return standing
  }
}

function devicesAfter(
  devices: readonly KeyDevice[],
  standing: AccountKeyStanding,
  change: AccountKeyChange,
  now: number,
): readonly KeyDevice[] {
  if (change.kind === "open_with_nessa")
    return devices.map((each) => (each.here ? { ...each, nessaLetInAt: now } : each))
  if (change.kind === "remove_device" && standing.kind === "open") {
    const removed = devices.find(({ deviceId }) => deviceId === change.deviceId)
    if (!removed) return refuse("gone")
    if (removed.here) return refuse("not_allowed")
    if (!isSampleCode(change.code)) return refuse("wrong_code")
    return removed.signedIn
      ? devices.map((each) => (each === removed ? { ...removed, opens: false } : each))
      : devices.filter((each) => each !== removed)
  }
  if (change.kind === "sign_out_device")
    return devices.filter((each) => each.deviceId !== change.deviceId || each.here)
  if (
    change.kind === "start_over" ||
    (change.kind === "use_recovery_code" && standing.kind === "replaced")
  )
    return devices.filter(({ here }) => here)
  if (change.kind === "approve" && standing.kind === "open") {
    const asked = standing.requests.find((each) => each.requestId === change.requestId)
    return asked
      ? [
          ...devices,
          {
            deviceId: asked.requestId,
            name: asked.name,
            kind: "computer",
            here: false,
            opens: true,
            signedIn: true,
          },
        ]
      : devices
  }
  return devices
}

export interface InMemoryAccountKey extends AccountKeySource {
  readonly isOpen: () => boolean
}

export function inMemoryAccountKey(
  seed: AccountKeyStanding,
  ports: StandInPorts,
  vaultHasCode: () => boolean = () => true,
  others: readonly KeyDevice[] = [],
): InMemoryAccountKey {
  let standing = seed
  let devices: readonly KeyDevice[] = [...others, thisComputer]
  let made = 0
  const current = () => (standing = asOf(standing, ports.now()))
  const hearOtherDevice = () => {
    const asked = standing
    if (asked.kind !== "waiting") return
    ports.after(otherDeviceTakes, () => {
      const now = current()
      if (now !== asked) return
      standing = nextFromOtherDevice(now)
      part.tell()
    })
  }
  const endInTime = () => {
    const ends =
      standing.kind === "waiting"
        ? [standing.until]
        : standing.kind === "open"
          ? standing.requests.map(({ until }) => until)
          : []
    const stops = ends.map((until) => ports.after(until - ports.now(), () => part.tell()))
    return () => stops.forEach((stop) => stop())
  }
  const part = standIn<AccountKeyChange>(ports, (change) => {
    if (["create", "start_over"].includes(change.kind) && !vaultHasCode())
      refuse("recovery_code_missing")
    made += 1
    const before = current()
    const after = step(before, change, ports.now(), `asked-${made}`)
    devices = devicesAfter(devices, before, change, ports.now())
    standing = after
    if (change.kind === "ask_devices") endInTime()
    if (change.kind === "ask_devices" || change.kind === "confirm") hearOtherDevice()
  })
  const follow = (changed: () => void) => {
    const stops = [part.follow(changed), endInTime()]
    return () => stops.forEach((stop) => stop())
  }
  return {
    isOpen: () => current().kind === "open",
    standing: () => part.answer(current),
    devices: () =>
      part.answer(() => (current().kind === "open" ? devices : refuse("changed_since"))),
    change: part.change,
    follow,
    followDevices: follow,
  }
}
