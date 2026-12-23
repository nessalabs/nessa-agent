import {
  PairingEnrollee,
  PairingRefusalCode,
  nessaRelay,
  refusalCode,
  type ClientGroups,
  type ConnectionState,
  type PairingOwnerStatus,
  type PairingPendingResult,
  type PairingTunnelResult,
  type PairingRefusalCode as PairingRefusal,
} from "@nessa/client/internal"
import { linkedDevicesOf } from "../../adapters/linked-device"
import { introducedPhone } from "../../devices/adapters/introduced-phones"
import {
  DEVICE_KEY_BYTES,
  INVITATION_BYTES,
  bytesToHex,
  deviceKeyFingerprint,
  hexToBytes,
} from "../model/device-key"
import type {
  Approval,
  CreatedCode,
  Enrollment,
  EnrollmentPhase,
  Failure,
  FailureKind,
  LinkingChange,
  Outcome,
  ReadValue,
  TerminalCause,
} from "../model/linked-devices"
import type {
  TunnelChange,
  TunnelFailure,
  TunnelRead,
  TunnelSaved,
} from "../model/tunnel"

/**
 * Who a code from this window enrolls: the owner's own phone, which then
 * reads and writes every chat as the owner, with no per-chat share. The
 * owner still compares the fingerprint and approves the exact key.
 */
const ENROLLEE = { enrollee: PairingEnrollee.OwnerPhone }

export interface LinkedDevicesClient {
  readonly calls: Pick<ClientGroups, "connection" | "machines" | "organization">
  readonly connectionState: ConnectionState
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

/** How the connection stands, as the tab follows it. */
export type LinkedDevicesConnection =
  { readonly type: "connected" } | { readonly type: "unreachable" }

/** Pairing and linked devices, as Settings manages them. */
export interface LinkedDevicesGateway {
  /** How often a quiet tab reads again. `0` does not poll. */
  readonly pollMs: number
  /** How long the switch waits for a restarting gateway to answer again. */
  readonly switchWaitMs: number
  follow(handler: (connection: LinkedDevicesConnection) => void): () => void
  read(): Promise<Outcome<ReadValue>>
  create(): Promise<Outcome<CreatedCode>>
  cancel(invitationId: string): Promise<Outcome<Enrollment>>
  /** Cancel, and only then create. A failed cancel does not create. */
  refresh(invitationId: string): Promise<Outcome<CreatedCode>>
  approve(invitationId: string, deviceKey: string): Promise<Outcome<Approval>>
  deny(invitationId: string): Promise<Outcome<Enrollment>>
  status(invitationId: string): Promise<Outcome<Enrollment>>
  revoke(credentialId: string): Promise<Outcome<{ credentialId: string }>>
  /** Turn native linking on or off; answered whether or not it is on now. */
  setLinking(enabled: boolean): Promise<Outcome<LinkingChange>>
  /** The saved web tunnel, without its token, and the running one. */
  tunnel(): Promise<Outcome<TunnelRead>>
  /** Change the web tunnel; answered whether or not it applies now. */
  setTunnel(change: TunnelChange): Promise<Outcome<TunnelSaved>>
}

/** The pairing refusals, each one sentence in the model. */
const pairingFailure: Record<PairingRefusal, FailureKind> = {
  [PairingRefusalCode.PairingNotConfigured]: "notConfigured",
  [PairingRefusalCode.PairingNotFound]: "notFound",
  [PairingRefusalCode.PairingSlotOccupied]: "slotOccupied",
  [PairingRefusalCode.PairingCapacity]: "capacity",
  [PairingRefusalCode.PairingConflict]: "conflict",
  [PairingRefusalCode.PairingIneligible]: "ineligible",
  [PairingRefusalCode.PairingBusy]: "busy",
  [PairingRefusalCode.PairingUnavailable]: "unavailable",
  [PairingRefusalCode.PairingAddressInUse]: "addressInUse",
  [PairingRefusalCode.PairingAuditUnavailable]: "auditUnavailable",
  [PairingRefusalCode.PairingLinkingOff]: "linkingOff",
  [PairingRefusalCode.PairingTunnelIncomplete]: "tunnelIncomplete",
  [PairingRefusalCode.Forbidden]: "refused",
  [PairingRefusalCode.Unauthorized]: "unauthorized",
  [PairingRefusalCode.InvalidRequest]: "invalid",
  [PairingRefusalCode.TemporarilyUnavailable]: "temporarilyUnavailable",
}

const failures = {
  ...pairingFailure,
  credential_not_found: "credentialMissing",
  credential_conflict: "conflict",
  credential_capacity: "capacity",
} as const satisfies Record<string, FailureKind>

/** Total over the protocol's phases, so one it adds does not pass as a phase the window has no row for. */
function phaseOf(phase: PairingOwnerStatus["phase"]): EnrollmentPhase {
  switch (phase) {
    case "available":
    case "claimed":
    case "approved":
    case "staging":
    case "active":
    case "terminal":
      return phase
    default: {
      const unexpected: never = phase
      return unexpected
    }
  }
}

/** Total over the protocol's terminal causes. */
function terminalOf(
  cause: NonNullable<PairingOwnerStatus["terminal"]>["cause"],
): TerminalCause {
  switch (cause) {
    case "expired":
      return "expired"
    case "cancelled":
      return "cancelled"
    case "denied":
      return "denied"
    case "credential_revoked":
      return "revoked"
    case "restarted":
      return "restarted"
    default: {
      const unexpected: never = cause
      return unexpected
    }
  }
}

export function failureOf(error: unknown): Failure {
  const code = refusalCode(error)
  if (code !== undefined && Object.hasOwn(failures, code))
    return { kind: failures[code as keyof typeof failures] }
  return { kind: "unanswered" }
}

/** The running tunnel's failure in the window's words; one this build does not know is "other". */
function tunnelFailureOf(failure: string | undefined): TunnelFailure | undefined {
  switch (failure) {
    case undefined:
      return undefined
    case "unsupported":
    case "download":
    case "unverified":
    case "ingress":
    case "storage":
    case "token":
    case "start":
      return failure
    case "not_ready":
      return "notReady"
    default:
      return "other"
  }
}

function tunnelOf(answer: PairingTunnelResult): TunnelRead {
  const failure = tunnelFailureOf(answer.failure)
  return {
    enabled: answer.enabled,
    mode: answer.mode,
    hasToken: answer.hasToken,
    ingress: answer.ingress,
    status: answer.status,
    ...(answer.hostname !== undefined ? { hostname: answer.hostname } : {}),
    ...(answer.address !== undefined ? { address: answer.address } : {}),
    ...(failure ? { failure } : {}),
    ...(answer.relay !== undefined
      ? {
          relay:
            answer.relay === nessaRelay
              ? { kind: "nessa" as const }
              : { kind: "other" as const, address: answer.relay },
        }
      : {}),
  }
}

const unanswered = <T>(): Outcome<T> => ({ ok: false, failure: { kind: "unanswered" } })

function bytesOf(hex: string, length: number): number[] | undefined {
  const bytes = hexToBytes(hex)
  return bytes && bytes.length === length ? bytes : undefined
}

async function enrollmentOf(status: PairingOwnerStatus): Promise<Enrollment> {
  const claimed = status.claimedDeviceKey
  const fingerprint = claimed
    ? await deviceKeyFingerprint(Uint8Array.from(claimed)).catch(() => undefined)
    : undefined
  const introduced = await introducedPhone(status)
  return {
    invitationId: bytesToHex(status.invitationId),
    phase: phaseOf(status.phase),
    expiresAtMs: status.expiresAtMs,
    ...(claimed ? { deviceKey: bytesToHex(claimed) } : {}),
    ...(fingerprint ? { fingerprint } : {}),
    ...(status.credentialId ? { credentialId: status.credentialId } : {}),
    ...(status.terminal ? { terminal: terminalOf(status.terminal.cause) } : {}),
    ...(introduced ? { introduced } : {}),
  }
}

async function outcomeOf<T>(run: () => Promise<T>): Promise<Outcome<T>> {
  try {
    return { ok: true, value: await run() }
  } catch (error) {
    return { ok: false, failure: failureOf(error) }
  }
}

async function readAll({ calls }: LinkedDevicesClient): Promise<Outcome<ReadValue>> {
  let pending: PairingPendingResult
  try {
    pending = await calls.machines.listPairings()
  } catch (error) {
    const failure = failureOf(error)
    if (failure.kind === "notConfigured") return { ok: true, value: { kind: "off" } }
    if (failure.kind === "refused") return { ok: true, value: { kind: "refused" } }
    return { ok: false, failure }
  }
  const devices = await linkedDevicesOf(calls).catch(() => undefined)
  if (!devices) return unanswered()
  return outcomeOf(async () => {
    const enrollments = await Promise.all(pending.items.map(enrollmentOf))
    return { kind: "on", enrollments, devices }
  })
}

export function linkedDevicesGateway(options: {
  readonly connected: () => Promise<LinkedDevicesClient>
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs?: number
  readonly pollMs?: number
  readonly switchWaitMs?: number
}): LinkedDevicesGateway {
  const { connected, after } = options
  const retryMs = options.retryMs ?? 2_000
  const client = () => connected()
  return {
    pollMs: options.pollMs ?? 4_000,
    // A drain finishes its running turns first, so a restart can take a while.
    switchWaitMs: options.switchWaitMs ?? 60_000,
    follow(handler) {
      let stopped = false
      let off = () => {}
      let cancelRetry = () => {}
      const retry = () => {
        cancelRetry = after(retryMs, attempt)
      }
      function attempt() {
        connected().then(
          (current) => {
            if (stopped) return
            const tell = (connection: ConnectionState) => {
              if (stopped) return
              if (connection.status === "connected") {
                handler({ type: "connected" })
                return
              }
              handler({ type: "unreachable" })
              if (connection.status === "closed") {
                off()
                retry()
              }
            }
            off = current.onConnectionStateChange(tell)
            tell(current.connectionState)
          },
          () => {
            if (stopped) return
            handler({ type: "unreachable" })
            retry()
          },
        )
      }
      attempt()
      return () => {
        stopped = true
        off()
        cancelRetry()
      }
    },
    read: () => client().then(readAll, () => unanswered()),
    create: () =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const created = await calls.machines.createPairing(ENROLLEE)
            return { code: created.code, enrollment: await enrollmentOf(created.status) }
          }),
        () => unanswered(),
      ),
    cancel: (invitationId) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await calls.machines.cancelPairing({ invitationId: id }))
          }),
        () => unanswered(),
      ),
    async refresh(invitationId) {
      const calls = await client().then(
        (current) => current.calls,
        () => undefined,
      )
      if (!calls) return unanswered()
      const id = bytesOf(invitationId, INVITATION_BYTES)
      if (!id) return unanswered()
      try {
        await calls.machines.cancelPairing({ invitationId: id })
      } catch (error) {
        return { ok: false, failure: failureOf(error) }
      }
      try {
        const created = await calls.machines.createPairing(ENROLLEE)
        return {
          ok: true,
          value: { code: created.code, enrollment: await enrollmentOf(created.status) },
        }
      } catch (error) {
        return { ok: false, failure: failureOf(error), cancelled: true }
      }
    },
    setLinking: (enabled) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const changed = await calls.machines.setPairingLinking({ enabled })
            return { enabled: changed.enabled, applies: changed.applies }
          }),
        () => unanswered(),
      ),
    tunnel: () =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => tunnelOf(await calls.machines.getPairingTunnel())),
        () => unanswered(),
      ),
    setTunnel: (change) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const saved = await calls.machines.setPairingTunnel(change)
            return { enabled: saved.enabled, mode: saved.mode, applies: saved.applies }
          }),
        () => unanswered(),
      ),
    approve: (invitationId, deviceKey) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            const key = bytesOf(deviceKey, DEVICE_KEY_BYTES)
            if (!id || !key) throw new Error("approval id")
            const approved = await calls.machines.approvePairing({
              invitationId: id,
              deviceKey: key,
            })
            return {
              enrollment: await enrollmentOf(approved.status),
              ...(approved.activationStopped
                ? { activationStopped: approved.activationStopped }
                : {}),
            }
          }),
        () => unanswered(),
      ),
    deny: (invitationId) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await calls.machines.denyPairing({ invitationId: id }))
          }),
        () => unanswered(),
      ),
    status: (invitationId) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await calls.machines.getPairing({ invitationId: id }))
          }),
        () => unanswered(),
      ),
    revoke: (credentialId) =>
      client().then(
        ({ calls }) =>
          outcomeOf(async () => {
            const revoked = await calls.organization.revokeCredential({ credentialId })
            return { credentialId: revoked.credentialId }
          }),
        () => unanswered(),
      ),
  }
}
