/**
 * The gateway's linked devices, for Settings: `client.pairing`,
 * `client.credentials` and `client.auth` read into the model's words
 * (`model/linked-devices.ts`). Who may pair is the gateway's to say, by its
 * answers; nothing here reads the credential's grants to decide that. Each
 * pairing refusal is mapped by a total table, so a code the protocol adds is
 * a type error here rather than a sentence nobody wrote.
 *
 * Which credentials are linked devices is `../../adapters/linked-device.ts`,
 * which the share dialog reads too. If the session cannot be read, no device
 * is listed: the session credential must not be offered for revoke.
 */
import {
  NessaMutationError,
  NessaPairingError,
  PairingEnrollee,
  PairingRefusalCode,
  nessaRelay,
  type AuthApi,
  type ConnectionState,
  type CredentialApi,
  type CredentialMetadata,
  type PairingApi,
  type PairingRefusalCode as PairingRefusal,
} from "@nessa/client/internal"
import { linkedDeviceOf } from "../../adapters/linked-device"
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

type OwnerStatus = Awaited<ReturnType<PairingApi["status"]>>

/**
 * Who a code from this window enrolls: the owner's own phone, which then
 * reads and writes every chat as the owner, with no per-chat share. The
 * owner still compares the fingerprint and approves the exact key.
 */
const ENROLLEE = { enrollee: PairingEnrollee.OwnerPhone }

/** What Settings asks of the window's gateway client. */
export interface LinkedDevicesClient {
  readonly pairing: PairingApi
  readonly credentials: CredentialApi
  readonly auth: AuthApi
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

/** Credential admin codes these methods answer with, beside the session codes. */
const credentialFailure = {
  forbidden: "refused",
  unauthorized: "unauthorized",
  invalid_request: "invalid",
  temporarily_unavailable: "temporarilyUnavailable",
  credential_not_found: "credentialMissing",
  credential_conflict: "conflict",
  credential_capacity: "capacity",
} as const satisfies Record<string, FailureKind>

/** Total over the protocol's phases, so one it adds does not pass as a phase the window has no row for. */
function phaseOf(phase: OwnerStatus["phase"]): EnrollmentPhase {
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
function terminalOf(cause: NonNullable<OwnerStatus["terminal"]>["cause"]): TerminalCause {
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

/** What a failed call means to the tab. A code this build does not know is unanswered. */
export function failureOf(error: unknown): Failure {
  if (error instanceof NessaPairingError)
    return { kind: error.refusal ? pairingFailure[error.refusal] : "unanswered" }
  if (error instanceof NessaMutationError) {
    const code = error.code
    if (typeof code === "string" && Object.hasOwn(credentialFailure, code))
      return { kind: credentialFailure[code as keyof typeof credentialFailure] }
  }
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

type TunnelAnswer = Awaited<ReturnType<PairingApi["tunnel"]>>

function tunnelOf(answer: TunnelAnswer): TunnelRead {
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

async function enrollmentOf(status: OwnerStatus): Promise<Enrollment> {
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

/**
 * Reads linking, what is still unfinished, and the devices. Native linking
 * off and a refused owner are reads that succeeded: they are the state.
 * A session that cannot be read lists no device.
 */
async function readAll(client: LinkedDevicesClient): Promise<Outcome<ReadValue>> {
  let pending: Awaited<ReturnType<PairingApi["pending"]>>
  try {
    pending = await client.pairing.pending()
  } catch (error) {
    const failure = failureOf(error)
    if (failure.kind === "notConfigured") return { ok: true, value: { kind: "off" } }
    if (failure.kind === "refused") return { ok: true, value: { kind: "refused" } }
    return { ok: false, failure }
  }
  let sessionId: string
  let credentials: CredentialMetadata[]
  let outdated: ReadonlySet<string>
  try {
    const [session, listed] = await Promise.all([
      client.auth.session(),
      client.credentials.list(),
    ])
    sessionId = session.credentialId
    ;({ credentials, outdated } = listed)
  } catch (error) {
    return { ok: false, failure: failureOf(error) }
  }
  const enrollments = await Promise.all(pending.items.map(enrollmentOf))
  const devices = credentials.flatMap((credential) => {
    const device = linkedDeviceOf(credential, sessionId, outdated)
    return device ? [device] : []
  })
  return { ok: true, value: { kind: "on", enrollments, devices } }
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
        (current) =>
          outcomeOf(async () => {
            const created = await current.pairing.create(ENROLLEE)
            return { code: created.code, enrollment: await enrollmentOf(created.status) }
          }),
        () => unanswered(),
      ),
    cancel: (invitationId) =>
      client().then(
        (current) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await current.pairing.cancel(id))
          }),
        () => unanswered(),
      ),
    async refresh(invitationId) {
      const current = await client().catch(() => undefined)
      if (!current) return unanswered()
      const id = bytesOf(invitationId, INVITATION_BYTES)
      if (!id) return unanswered()
      try {
        await current.pairing.cancel(id)
      } catch (error) {
        return { ok: false, failure: failureOf(error) }
      }
      try {
        const created = await current.pairing.create(ENROLLEE)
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
        (current) =>
          outcomeOf(async () => {
            const changed = await current.pairing.setLinking(enabled)
            return { enabled: changed.enabled, applies: changed.applies }
          }),
        () => unanswered(),
      ),
    tunnel: () =>
      client().then(
        (current) => outcomeOf(async () => tunnelOf(await current.pairing.tunnel())),
        () => unanswered(),
      ),
    setTunnel: (change) =>
      client().then(
        (current) =>
          outcomeOf(async () => {
            const saved = await current.pairing.setTunnel(change)
            return { enabled: saved.enabled, mode: saved.mode, applies: saved.applies }
          }),
        () => unanswered(),
      ),
    approve: (invitationId, deviceKey) =>
      client().then(
        (current) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            const key = bytesOf(deviceKey, DEVICE_KEY_BYTES)
            if (!id || !key) throw new Error("approval id")
            const approved = await current.pairing.approve(id, key)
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
        (current) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await current.pairing.deny(id))
          }),
        () => unanswered(),
      ),
    status: (invitationId) =>
      client().then(
        (current) =>
          outcomeOf(async () => {
            const id = bytesOf(invitationId, INVITATION_BYTES)
            if (!id) throw new Error("invitation id")
            return enrollmentOf(await current.pairing.status(id))
          }),
        () => unanswered(),
      ),
    revoke: (credentialId) =>
      client().then(
        (current) =>
          outcomeOf(async () => {
            const revoked = await current.credentials.revoke(credentialId)
            return { credentialId: revoked.credentialId }
          }),
        () => unanswered(),
      ),
  }
}
