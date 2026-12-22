import { vaultBiometrics, vaultCommand } from "../../host"
import {
  biometricFailures,
  VaultRefusal,
  type BiometricStatus,
  type VaultBiometrics,
  type VaultSource,
  type VaultFailure,
  type VaultState,
} from "../application/ports"
import {
  VaultErrorCode,
  VaultState as States,
  VaultPassphraseChangeState,
} from "@nessa/client"
let statusRead: Promise<VaultState> | undefined
/** Native windows share the host's retained child, across onboarding/reloads. */
export const nativeVault: VaultSource = {
  status: () => {
    // React mount replay and focus can ask together. Only this secret-free read
    // is coalesced; setup/unlock/lock are never queued or replayed.
    if (!statusRead)
      statusRead = call("status").finally(() => {
        statusRead = undefined
      })
    return statusRead
  },
  setup: (passphrase, remember) => call("setup", passphrase, remember),
  unlock: (passphrase, remember) => call("unlock", passphrase, remember),
  changePassphrase: (passphrase) => call("changePassphrase", passphrase),
  lock: () => call("lock"),
  biometrics: {
    status: () => biometricStatus("status"),
    unlock: async () => {
      let raw: unknown
      try {
        raw = await vaultBiometrics({ operation: "unlock" })
      } catch (cause) {
        if (biometricFailures.some((known) => known === cause))
          throw new VaultRefusal(cause as (typeof biometricFailures)[number])
        refuse(cause, "vault_unavailable")
      }
      return reply(raw, "unlock", "vault_unavailable")
    },
    forget: () => biometricStatus("forget"),
  } satisfies VaultBiometrics,
}
async function call(
  operation: "status" | "setup" | "unlock" | "lock" | "changePassphrase",
  passphrase?: string,
  remember?: boolean,
): Promise<VaultState> {
  let raw: unknown
  const unknown =
    operation === "changePassphrase" ? "vault_change_not_confirmed" : "vault_unavailable"
  try {
    raw = await vaultCommand({
      operation,
      ...(passphrase === undefined ? {} : { passphrase }),
      ...(remember ? { remember: true } : {}),
    })
  } catch (cause) {
    refuse(cause, unknown)
  }
  return reply(raw, operation, unknown)
}
/** Only the native command's closed serialized refusal codes are trusted;
 * arbitrary errors can follow delivery and must remain unconfirmed. */
function refuse(cause: unknown, unknown: VaultFailure): never {
  switch (cause) {
    case "vault_busy":
      throw new VaultRefusal("vault_busy")
    case "forbidden":
      throw new VaultRefusal("vault_forbidden")
    case "vault_unavailable":
      throw new VaultRefusal("vault_unavailable")
    case "vault_change_not_confirmed":
      throw new VaultRefusal("vault_change_not_confirmed")
    default:
      throw new VaultRefusal(unknown)
  }
}
/** `{available, saved}`, both booleans and nothing else; anything else is
 * read as no Touch ID, so the passphrase form stays the way in. */
async function biometricStatus(operation: "status" | "forget"): Promise<BiometricStatus> {
  let raw: unknown
  try {
    raw = await vaultBiometrics({ operation })
  } catch {
    return { available: false, saved: false }
  }
  if (typeof raw !== "object" || raw === null || Array.isArray(raw))
    return { available: false, saved: false }
  const value = raw as Record<string, unknown>
  const available = Object.hasOwn(value, "available") ? value.available : undefined
  const saved = Object.hasOwn(value, "saved") ? value.saved : undefined
  return Object.keys(value).length === 2 &&
    typeof available === "boolean" &&
    typeof saved === "boolean"
    ? { available, saved: available && saved }
    : { available: false, saved: false }
}
function reply(
  raw: unknown,
  operation: "status" | "setup" | "unlock" | "lock" | "changePassphrase",
  unknown: VaultFailure,
): VaultState {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw))
    throw new VaultRefusal(unknown)
  const value = raw as Record<string, unknown>
  if (
    Object.hasOwn(value, "ok") &&
    value.ok === true &&
    Object.keys(value).length === 2 &&
    Object.hasOwn(value, "status") &&
    typeof value.status === "object" &&
    value.status !== null
  ) {
    const status = value.status as Record<string, unknown>
    const state = Object.hasOwn(status, "state") ? status.state : undefined
    if (
      !Array.isArray(status) &&
      (operation === "changePassphrase"
        ? Object.keys(status).length === 1 && state === VaultPassphraseChangeState.Locked
        : Object.values(States).some((known) => known === state) && standing(status))
    )
      return state as VaultState
  }
  const code = Object.hasOwn(value, "code") ? value.code : undefined
  if (
    !Object.hasOwn(value, "ok") ||
    value.ok !== false ||
    Object.keys(value).length !== 2
  )
    throw new VaultRefusal(unknown)
  throw new VaultRefusal(
    Object.values(VaultErrorCode).some((known) => known === code)
      ? (code as VaultFailure)
      : unknown,
  )
}
/** What a status says beside its state, and nothing else. */
function standing(status: Record<string, unknown>): boolean {
  const { shortPassword, retryAfterSeconds, recoveryCodeSetAt } = status
  const has = (key: string) => Object.hasOwn(status, key)
  return (
    has("shortPassword") &&
    typeof shortPassword === "boolean" &&
    has("retryAfterSeconds") &&
    Number.isSafeInteger(retryAfterSeconds) &&
    (!has("recoveryCodeSetAt") || Number.isSafeInteger(recoveryCodeSetAt)) &&
    Object.keys(status).length === (has("recoveryCodeSetAt") ? 4 : 3)
  )
}
