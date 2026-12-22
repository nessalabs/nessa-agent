import { vaultBiometrics, vaultCommand } from "../../host"
import {
  biometricFailures,
  VaultRefusal,
  type BiometricStatus,
  type VaultBiometrics,
  type VaultSource,
  type VaultFailure,
  type VaultState,
  type VaultStatus,
} from "../application/ports"
import {
  VaultErrorCode,
  VaultState as States,
  VaultPassphraseChangeState,
} from "@nessa/client"
let statusRead: Promise<VaultStatus> | undefined
let commanding: Promise<unknown> | undefined
/** Native windows share the host's retained child, across onboarding/reloads. */
export const nativeVault: VaultSource = {
  status: () => {
    // React mount replay and focus can ask together. Only this secret-free read
    // is coalesced; setup/unlock/lock are never queued or replayed.
    if (!statusRead)
      statusRead = call("status")
        .then(standing)
        .finally(() => {
          statusRead = undefined
        })
    return statusRead
  },
  setup: (passphrase, remember) => moved("setup", { passphrase }, remember),
  unlock: (passphrase, remember) => moved("unlock", { passphrase }, remember),
  changePassphrase: async (passphrase) => {
    const status = await call("changePassphrase", { passphrase })
    if (
      Object.keys(status).length !== 1 ||
      status.state !== VaultPassphraseChangeState.Locked
    )
      throw new VaultRefusal(lost("changePassphrase"))
    return status.state
  },
  makeRecoveryCode: async () => {
    const { code } = await call("makeRecoveryCode")
    if (typeof code !== "string" || code === "")
      throw new VaultRefusal("vault_unavailable")
    return code
  },
  confirmRecoveryCode: (code) => moved("confirmRecoveryCode", { code }),
  unlockWithRecoveryCode: (code) => moved("unlockWithRecoveryCode", { code }),
  lock: () => moved("lock"),
  biometrics: {
    status: () => biometricStatus("status"),
    unlock: async () => {
      let raw: unknown
      try {
        raw = await onThePipe(() => vaultBiometrics({ operation: "unlock" }))
      } catch (cause) {
        if (biometricFailures.some((known) => known === cause))
          throw new VaultRefusal(cause as (typeof biometricFailures)[number])
        refuse(cause, "vault_unavailable")
      }
      return standing(reply(raw, "status", "vault_unavailable")).state
    },
    forget: () => biometricStatus("forget"),
  } satisfies VaultBiometrics,
}
type Operation = Parameters<typeof vaultCommand>[0]["operation"]
type Typed = { readonly passphrase: string } | { readonly code: string }
type Fields = Record<string, unknown>

function lost(operation: Operation): VaultFailure {
  switch (operation) {
    case "changePassphrase":
      return "vault_change_not_confirmed"
    case "confirmRecoveryCode":
      return "vault_recovery_code_not_confirmed"
    default:
      return "vault_unavailable"
  }
}
async function moved(
  operation: Operation,
  typed?: Typed,
  remember?: boolean,
): Promise<VaultState> {
  return standing(await call(operation, typed, remember), lost(operation)).state
}
const settled = (outstanding: Promise<unknown>) => outstanding.then(ignore, ignore)
const ignore = () => {}

function afterCommand<T>(read: () => Promise<T>): Promise<T> {
  return commanding ? settled(commanding).then(read) : read()
}
function onThePipe<T>(send: () => Promise<T>): Promise<T> {
  const sent = statusRead ? settled(statusRead).then(send) : send()
  commanding = sent
  void settled(sent).then(() => {
    if (commanding === sent) commanding = undefined
  })
  return sent
}
async function call(
  operation: Operation,
  typed?: Typed,
  remember?: boolean,
): Promise<Fields> {
  let raw: unknown
  try {
    const send = () =>
      vaultCommand({ operation, ...typed, ...(remember ? { remember: true } : {}) })
    raw = await (operation === "status" ? afterCommand(send) : onThePipe(send))
  } catch (cause) {
    refuse(cause, lost(operation))
  }
  return reply(raw, operation === "makeRecoveryCode" ? "made" : "status", lost(operation))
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
    case "vault_recovery_code_not_confirmed":
      throw new VaultRefusal("vault_recovery_code_not_confirmed")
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
function isFields(value: unknown): value is Fields {
  return typeof value === "object" && value !== null && !Array.isArray(value)
}
function reply(raw: unknown, holds: "status" | "made", unknown: VaultFailure): Fields {
  if (!isFields(raw) || Object.keys(raw).length !== 2 || !Object.hasOwn(raw, "ok"))
    throw new VaultRefusal(unknown)
  if (raw.ok === true && Object.hasOwn(raw, holds) && isFields(raw[holds]))
    return raw[holds]
  const code = raw.ok === false && Object.hasOwn(raw, "code") ? raw.code : undefined
  throw new VaultRefusal(
    Object.values(VaultErrorCode).some((known) => known === code)
      ? (code as VaultFailure)
      : unknown,
  )
}
function standing(
  status: Fields,
  unknown: VaultFailure = "vault_unavailable",
): VaultStatus {
  const has = (key: string) => Object.hasOwn(status, key)
  const state = Object.values(States).find(
    (known) => has("state") && known === status.state,
  )
  const { shortPassword, retryAfterSeconds, recoveryCodeSetAt } = status
  if (
    state === undefined ||
    typeof shortPassword !== "boolean" ||
    typeof retryAfterSeconds !== "number" ||
    !Number.isSafeInteger(retryAfterSeconds) ||
    !(
      recoveryCodeSetAt === undefined ||
      (typeof recoveryCodeSetAt === "number" && Number.isSafeInteger(recoveryCodeSetAt))
    ) ||
    Object.keys(status).length !== (has("recoveryCodeSetAt") ? 4 : 3)
  )
    throw new VaultRefusal(unknown)
  return {
    state,
    shortPassword,
    retryAfterSeconds,
    ...(recoveryCodeSetAt === undefined ? {} : { recoveryCodeSetAt }),
  }
}
