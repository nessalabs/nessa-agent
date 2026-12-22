import type { AccountKeySource } from "../../application/ports"
import type { AccountKeyChange, AccountKeyStanding } from "../../model/account-key"
import { CloudRefused } from "../../model/refusal"
import { standIn, type StandInPorts } from "./stand-in"

export const sampleRecoveryCode = "7KQM-4TXD-91RA-VH3E"
export const sampleNumber = "4182"
export const askLasts = 10 * 60_000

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

function step(
  standing: AccountKeyStanding,
  change: AccountKeyChange,
  now: number,
): AccountKeyStanding {
  switch (change.kind) {
    case "create":
      return standing.kind === "none" ? opened : refuse("not_allowed")
    case "ask_devices":
      return standing.kind === "locked"
        ? {
            kind: "waiting",
            devices: standing.devices,
            number: sampleNumber,
            until: now + askLasts,
          }
        : refuse("not_allowed")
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
      return standing.kind === "open"
        ? whileOpen(standing, change, now)
        : refuse("locked")
  }
}

function whileOpen(
  standing: Extract<AccountKeyStanding, { kind: "open" }>,
  change: Exclude<
    AccountKeyChange,
    { kind: "create" | "ask_devices" | "stop_asking" | "use_recovery_code" }
  >,
  now: number,
): AccountKeyStanding {
  switch (change.kind) {
    case "approve":
    case "turn_away": {
      const asked = standing.requests.find((each) => each.requestId === change.requestId)
      if (!asked || now >= asked.until) return refuse("gone")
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
  const part = standIn<AccountKeyChange>(ports, (change) => {
    if (change.kind === "create" && !vaultHasCode) refuse("recovery_code_missing")
    standing = step(standing, change, ports.now())
  })
  return {
    isOpen: () => standing.kind === "open",
    standing: () => part.answer(() => standing),
    change: part.change,
    follow: part.follow,
  }
}
