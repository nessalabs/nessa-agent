import type { AccountKeySource } from "../../application/ports"
import type { AccountKeyChange, AccountKeyStanding } from "../../model/account-key"
import { CloudRefused } from "../../model/refusal"
import { standIn, type StandInPorts } from "./stand-in"

export const sampleRecoveryCode = "7KQM-4TXD-91RA-VH3E"
export const sampleNumber = "418207"
export const askLasts = 10 * 60_000
export const otherDeviceTakes = 2_000

const opened: Extract<AccountKeyStanding, { kind: "open" }> = {
  kind: "open",
  servers: "only_me",
  requests: [],
}

function refuse(
  kind: "not_allowed" | "gone" | "wrong_code" | "locked" | "recovery_code_missing",
): never {
  throw new CloudRefused({ kind })
}

function asOf(standing: AccountKeyStanding, now: number): AccountKeyStanding {
  if (standing.kind === "waiting" && now >= standing.until)
    return { kind: "locked", devices: standing.devices }
  return standing.kind === "open"
    ? { ...standing, requests: standing.requests.filter(({ until }) => now < until) }
    : standing
}

function nextFromOtherDevice(standing: AccountKeyStanding): AccountKeyStanding {
  if (standing.kind !== "waiting") return standing
  if (standing.number === undefined) return { ...standing, number: sampleNumber }
  return standing.confirmed ? opened : standing
}

function step(
  standing: AccountKeyStanding,
  change: AccountKeyChange,
  now: number,
  requestId: string,
): AccountKeyStanding {
  switch (change.kind) {
    case "create":
      return standing.kind === "none" ? opened : refuse("not_allowed")
    case "ask_devices":
      return standing.kind === "locked"
        ? {
            kind: "waiting",
            requestId,
            devices: standing.devices,
            confirmed: false,
            until: now + askLasts,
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
        ? { kind: "locked", devices: standing.devices }
        : refuse("not_allowed")
    case "use_recovery_code":
      if (standing.kind !== "locked" && standing.kind !== "waiting")
        return refuse("not_allowed")
      return change.code.trim().toUpperCase() === sampleRecoveryCode
        ? opened
        : refuse("wrong_code")
    default:
      return standing.kind === "open" ? whileOpen(standing, change) : refuse("locked")
  }
}

function whileOpen(
  standing: Extract<AccountKeyStanding, { kind: "open" }>,
  change: Exclude<
    AccountKeyChange,
    { kind: "create" | "ask_devices" | "confirm" | "stop_asking" | "use_recovery_code" }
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
    case "stop_servers":
      return standing.servers === "servers"
        ? { ...standing, servers: "changing" }
        : standing
  }
}

export interface InMemoryAccountKey extends AccountKeySource {
  readonly isOpen: () => boolean
}

export function inMemoryAccountKey(
  seed: AccountKeyStanding,
  ports: StandInPorts,
  vaultHasCode = true,
): InMemoryAccountKey {
  let standing = seed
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
    if (change.kind === "create" && !vaultHasCode) refuse("recovery_code_missing")
    made += 1
    standing = step(current(), change, ports.now(), `asked-${made}`)
    if (change.kind === "ask_devices") endInTime()
    if (change.kind === "ask_devices" || change.kind === "confirm") hearOtherDevice()
  })
  return {
    isOpen: () => current().kind === "open",
    standing: () => part.answer(current),
    change: part.change,
    follow: (changed) => {
      const stops = [part.follow(changed), endInTime()]
      return () => stops.forEach((stop) => stop())
    },
  }
}
