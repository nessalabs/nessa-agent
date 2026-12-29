import type { IntroducedPhone } from "../../devices/model/introduced-phones"
import type { LinkedDevice as LinkedCredential } from "../../model/linked-device"

export type Linking = "unknown" | "off" | "on" | "refused"

export type CodeState = "open" | "used" | "cancelled"

export interface ShownCode {
  readonly invitationId: string
  readonly code: string
  readonly expiresAtMs: number
  readonly state: CodeState
}

export interface WaitingDevice {
  readonly invitationId: string
  readonly phase: "claimed" | "approved" | "staging"
  readonly fingerprint?: string
  readonly deviceKey?: string
  readonly credentialId?: string
  readonly activation?: "retryable" | "permanent"
  readonly introduced?: IntroducedPhone
}

export interface LinkedDevice extends LinkedCredential {
  readonly fingerprint?: string
}

export type EnrollmentPhase =
  "available" | "claimed" | "approved" | "staging" | "active" | "terminal"

export type TerminalCause =
  "expired" | "cancelled" | "denied" | "revoked" | "restarted" | "signedOut"

export interface Enrollment {
  readonly invitationId: string
  readonly phase: EnrollmentPhase
  readonly expiresAtMs: number
  readonly fingerprint?: string
  readonly deviceKey?: string
  readonly credentialId?: string
  readonly terminal?: TerminalCause
  readonly introduced?: IntroducedPhone
}

export type LinkingApply = "unchanged" | "started" | "restarting"

export interface LinkingChange {
  readonly enabled: boolean
  readonly applies: LinkingApply
}

export interface Switching {
  readonly enabled: boolean
  readonly dropped: boolean
  readonly confirmed: boolean
}

export type ReadValue =
  | { readonly kind: "off" }
  | { readonly kind: "refused" }
  | {
      readonly kind: "on"
      readonly enrollments: readonly Enrollment[]
      readonly devices: readonly LinkedDevice[]
    }

export interface CreatedCode {
  readonly code: string
  readonly enrollment: Enrollment
}

export interface Approval {
  readonly enrollment: Enrollment
  readonly activationStopped?: "retryable" | "permanent"
}

export type FailureKind =
  | "notConfigured"
  | "refused"
  | "busy"
  | "unavailable"
  | "notFound"
  | "slotOccupied"
  | "addressInUse"
  | "auditUnavailable"
  | "linkingOff"
  | "tunnelIncomplete"
  | "capacity"
  | "conflict"
  | "ineligible"
  | "notSignedIn"
  | "invalid"
  | "credentialMissing"
  | "unanswered"

export interface Failure {
  readonly kind: FailureKind
}

export type Outcome<T> =
  | { readonly ok: true; readonly value: T }
  | {
      readonly ok: false
      readonly failure: Failure
      readonly cancelled?: boolean
    }

export type LinkingNoticeKind =
  FailureKind | "restarting" | "stalled" | "unconfirmed" | "linkingBusy"

export type NoticeKind =
  | FailureKind
  | "tryAgain"
  | "pairAgain"
  | "codeHidden"
  | "revoked"
  | "revokeUncertain"
  | "unreachable"

export interface Notice {
  readonly kind: NoticeKind
  readonly from: "read" | "action"
}

export type PendingRequest =
  | { readonly kind: "read"; readonly seq: number; readonly poll?: true }
  | { readonly kind: "create"; readonly seq: number }
  | { readonly kind: "cancel"; readonly seq: number; readonly invitationId: string }
  | { readonly kind: "refresh"; readonly seq: number; readonly invitationId: string }
  | {
      readonly kind: "approve"
      readonly seq: number
      readonly invitationId: string
      readonly deviceKey: string
    }
  | { readonly kind: "deny"; readonly seq: number; readonly invitationId: string }
  | { readonly kind: "status"; readonly seq: number; readonly invitationId: string }
  | { readonly kind: "revoke"; readonly seq: number; readonly credentialId: string }
  | { readonly kind: "setLinking"; readonly seq: number; readonly enabled: boolean }

export interface LinkedDevicesState {
  readonly connection: "connecting" | "connected" | "unreachable"
  readonly linking: Linking
  readonly code: ShownCode | null
  readonly hiddenInvitation: string | null
  readonly waiting: readonly WaitingDevice[]
  readonly devices: readonly LinkedDevice[]
  readonly notice: Notice | null
  readonly confirmRevoke: string | null
  readonly pending: PendingRequest | null
  readonly seq: number
  readonly switching: Switching | null
  readonly linkingNotice: LinkingNoticeKind | null
  readonly pairAfterLinking: boolean
}

export type LinkedDevicesEvent =
  | { readonly type: "connected" }
  | { readonly type: "unreachable" }
  | {
      readonly type: "answered"
      readonly seq: number
      readonly outcome: Outcome<unknown>
    }
  | { readonly type: "pair" }
  | { readonly type: "cancel"; readonly invitationId: string }
  | { readonly type: "refresh" }
  | { readonly type: "approve"; readonly invitationId: string }
  | { readonly type: "deny"; readonly invitationId: string }
  | { readonly type: "expired" }
  | { readonly type: "askRevoke"; readonly credentialId: string }
  | { readonly type: "cancelRevoke" }
  | { readonly type: "confirmRevoke" }
  | { readonly type: "poll" }
  | { readonly type: "setLinking"; readonly enabled: boolean }
  | { readonly type: "switchStalled" }

export function initialLinkedDevicesState(): LinkedDevicesState {
  return {
    connection: "connecting",
    linking: "unknown",
    code: null,
    hiddenInvitation: null,
    waiting: [],
    devices: [],
    notice: null,
    confirmRevoke: null,
    pending: null,
    seq: 0,
    switching: null,
    linkingNotice: null,
    pairAfterLinking: false,
  }
}

export function canToggle(state: LinkedDevicesState): boolean {
  return (
    state.connection === "connected" &&
    (state.linking === "on" || state.linking === "off") &&
    !busy(state) &&
    state.switching === null
  )
}

export function linkingShown(state: LinkedDevicesState): boolean {
  return state.switching ? state.switching.enabled : state.linking === "on"
}

export function canAct(state: LinkedDevicesState): boolean {
  return state.connection === "connected" && state.linking === "on" && !busy(state)
}

export function busy(state: LinkedDevicesState): boolean {
  return state.pending !== null && !(state.pending.kind === "read" && state.pending.poll)
}

export function canPoll(state: LinkedDevicesState): boolean {
  return (
    state.connection === "connected" &&
    state.pending === null &&
    state.confirmRevoke === null &&
    state.switching === null &&
    (state.linking === "on" || (state.linking === "unknown" && state.notice !== null))
  )
}

export function canPair(state: LinkedDevicesState): boolean {
  return (
    canAct(state) &&
    state.code === null &&
    state.hiddenInvitation === null &&
    state.confirmRevoke === null
  )
}

export function canStartPairing(state: LinkedDevicesState): boolean {
  return canPair(state) || (state.linking === "off" && canToggle(state))
}

const openInvitation = (state: LinkedDevicesState) =>
  state.code?.invitationId ?? state.hiddenInvitation

export function canReplace(state: LinkedDevicesState): boolean {
  return canAct(state) && openInvitation(state) !== null && state.confirmRevoke === null
}

export function canCancel(state: LinkedDevicesState): boolean {
  return (
    state.connection === "connected" &&
    state.linking === "on" &&
    state.switching === null &&
    state.confirmRevoke === null &&
    openInvitation(state) !== null &&
    (state.pending === null ||
      (state.pending.kind === "read" && state.pending.poll === true))
  )
}

export function approvable(device: WaitingDevice): boolean {
  return device.deviceKey !== undefined && device.fingerprint !== undefined
}

type RequestBody<T> = T extends unknown ? Omit<T, "seq"> : never

function begin(
  state: LinkedDevicesState,
  request: RequestBody<PendingRequest>,
  notice: Notice | null,
): LinkedDevicesState {
  const seq = state.seq + 1
  return { ...state, seq, notice, pending: { ...request, seq } }
}

const said = (kind: NoticeKind, from: Notice["from"]): Notice => ({ kind, from })

function sortedDevices(devices: readonly LinkedDevice[]): readonly LinkedDevice[] {
  return [...devices].sort(
    (a, b) => b.issuedAt - a.issuedAt || a.credentialId.localeCompare(b.credentialId),
  )
}

function closed(
  state: LinkedDevicesState,
  linking: "off" | "refused",
): LinkedDevicesState {
  return {
    ...state,
    pending: null,
    linking,
    code: null,
    hiddenInvitation: null,
    waiting: [],
    devices: [],
    confirmRevoke: null,
    notice: null,
  }
}

function project(
  state: LinkedDevicesState,
  value: Extract<ReadValue, { kind: "on" }>,
  poll: boolean,
): LinkedDevicesState {
  const enrollments = value.enrollments
  let code = state.code
  if (code) {
    const found = enrollments.find((each) => each.invitationId === code?.invitationId)
    if (!found) code = null
    else if (found.phase === "available")
      code = { ...code, expiresAtMs: found.expiresAtMs, state: "open" }
    else if (found.phase === "terminal" && found.terminal === "cancelled")
      code = { ...code, state: "cancelled" }
    else if (found.phase === "terminal" && found.terminal === "expired")
      code = { ...code, expiresAtMs: 0, state: "open" }
    else if (found.phase === "terminal") code = null
    else code = { ...code, state: "used" }
  }
  const hidden =
    code === null
      ? (enrollments.find((each) => each.phase === "available")?.invitationId ?? null)
      : null
  const waiting = enrollments.flatMap((each): WaitingDevice[] => {
    if (each.phase !== "claimed" && each.phase !== "approved" && each.phase !== "staging")
      return []
    const previous = state.waiting.find((row) => row.invitationId === each.invitationId)
    return [
      {
        invitationId: each.invitationId,
        phase: each.phase,
        ...(each.fingerprint ? { fingerprint: each.fingerprint } : {}),
        ...(each.deviceKey ? { deviceKey: each.deviceKey } : {}),
        ...(each.credentialId ? { credentialId: each.credentialId } : {}),
        ...(previous?.activation ? { activation: previous.activation } : {}),
        ...(each.introduced ? { introduced: each.introduced } : {}),
      },
    ]
  })
  const devices = sortedDevices(
    value.devices.map((device) => {
      const match = enrollments.find(
        (each) => each.credentialId === device.credentialId && each.fingerprint,
      )
      return match?.fingerprint ? { ...device, fingerprint: match.fingerprint } : device
    }),
  )
  const notice = noticeAfterRead(state, hidden !== null, poll)
  const confirm =
    state.confirmRevoke !== null &&
    devices.some((device) => device.credentialId === state.confirmRevoke)
      ? state.confirmRevoke
      : null
  return {
    ...state,
    pending: null,
    linking: "on",
    code,
    hiddenInvitation: hidden,
    waiting,
    devices,
    notice,
    confirmRevoke: confirm,
  }
}

function noticeAfterRead(
  state: LinkedDevicesState,
  hidden: boolean,
  poll: boolean,
): Notice | null {
  const spent = poll && state.notice?.kind === "revoked"
  if (state.notice?.from === "action" && !spent) return state.notice
  return hidden ? said("codeHidden", "read") : null
}

function wipeFor(failure: Failure): Partial<LinkedDevicesState> | null {
  if (failure.kind === "notConfigured")
    return {
      linking: "off",
      code: null,
      hiddenInvitation: null,
      waiting: [],
      devices: [],
      confirmRevoke: null,
    }
  if (failure.kind === "refused")
    return {
      linking: "refused",
      code: null,
      hiddenInvitation: null,
      waiting: [],
      devices: [],
      confirmRevoke: null,
    }
  return null
}

function failed(
  state: LinkedDevicesState,
  failure: Failure,
  options: {
    readonly clearCode?: boolean
    readonly thenRead?: boolean
    readonly from?: Notice["from"]
  },
): LinkedDevicesState {
  const notice = said(failure.kind, options.from ?? "action")
  const wipe = wipeFor(failure)
  const cleared = options.clearCode ? { code: null, hiddenInvitation: null } : {}
  const next: LinkedDevicesState = {
    ...state,
    ...cleared,
    ...wipe,
    pending: null,
    notice,
  }
  if (options.thenRead && next.linking === "on")
    return begin(next, { kind: "read" }, notice)
  return next
}

function withCode(
  state: LinkedDevicesState,
  created: CreatedCode,
  notice: Notice | null,
) {
  return begin(
    {
      ...state,
      pending: null,
      hiddenInvitation: null,
      code: {
        invitationId: created.enrollment.invitationId,
        code: created.code,
        expiresAtMs: created.enrollment.expiresAtMs,
        state: "open",
      },
    },
    { kind: "read" },
    notice,
  )
}

function waitingAfter(
  waiting: readonly WaitingDevice[],
  enrollment: Enrollment,
  activation: WaitingDevice["activation"],
): readonly WaitingDevice[] {
  const rest = waiting.filter((row) => row.invitationId !== enrollment.invitationId)
  if (
    enrollment.phase !== "claimed" &&
    enrollment.phase !== "approved" &&
    enrollment.phase !== "staging"
  )
    return rest
  return [
    ...rest,
    {
      invitationId: enrollment.invitationId,
      phase: enrollment.phase,
      ...(enrollment.fingerprint ? { fingerprint: enrollment.fingerprint } : {}),
      ...(enrollment.deviceKey ? { deviceKey: enrollment.deviceKey } : {}),
      ...(enrollment.credentialId ? { credentialId: enrollment.credentialId } : {}),
      ...(activation ? { activation } : {}),
    },
  ]
}

function answeredRead(
  before: LinkedDevicesState,
  pending: Extract<PendingRequest, { kind: "read" }>,
  outcome: Outcome<ReadValue>,
): LinkedDevicesState {
  const state: LinkedDevicesState = before.switching?.dropped
    ? { ...before, switching: null, linkingNotice: null }
    : outcome.ok && before.switching === null && before.linkingNotice === "unconfirmed"
      ? { ...before, linkingNotice: null }
      : before
  if (!outcome.ok) {
    const wipe = wipeFor(outcome.failure)
    const notice =
      pending.poll && state.notice?.from === "action"
        ? state.notice
        : said(outcome.failure.kind, "read")
    return { ...state, ...wipe, pending: null, notice }
  }
  if (outcome.value.kind === "off") return closed(state, "off")
  if (outcome.value.kind === "refused") return closed(state, "refused")
  return project(state, outcome.value, pending.poll === true)
}

function continuePairing(state: LinkedDevicesState): LinkedDevicesState {
  if (!state.pairAfterLinking || state.switching !== null || state.pending !== null)
    return state
  const settled = { ...state, pairAfterLinking: false }
  return canPair(settled) ? begin(settled, { kind: "create" }, null) : settled
}

function answeredCreate(
  state: LinkedDevicesState,
  outcome: Outcome<CreatedCode>,
): LinkedDevicesState {
  if (!outcome.ok)
    return failed(state, outcome.failure, {
      clearCode: outcome.cancelled === true,
      thenRead: true,
      from: outcome.failure.kind === "unanswered" ? "read" : "action",
    })
  return withCode(state, outcome.value, null)
}

function answeredApprove(
  state: LinkedDevicesState,
  outcome: Outcome<Approval>,
): LinkedDevicesState {
  if (!outcome.ok) return failed(state, outcome.failure, { thenRead: true })
  const { enrollment, activationStopped } = outcome.value
  const notice =
    activationStopped === "retryable"
      ? said("tryAgain", "action")
      : activationStopped === "permanent"
        ? said("pairAgain", "action")
        : null
  const code =
    state.code?.invitationId === enrollment.invitationId
      ? { ...state.code, state: "used" as const }
      : state.code
  return begin(
    {
      ...state,
      pending: null,
      code,
      waiting: waitingAfter(state.waiting, enrollment, activationStopped),
    },
    { kind: "read" },
    notice,
  )
}

function applyStatus(
  state: LinkedDevicesState,
  enrollment: Enrollment,
): LinkedDevicesState {
  let code = state.code
  if (code?.invitationId === enrollment.invitationId) {
    if (enrollment.phase === "terminal" && enrollment.terminal === "expired")
      code = { ...code, expiresAtMs: 0, state: "open" }
    else if (enrollment.phase === "terminal" && enrollment.terminal === "cancelled")
      code = { ...code, state: "cancelled" }
    else if (enrollment.phase === "available")
      code = { ...code, expiresAtMs: enrollment.expiresAtMs, state: "open" }
    else if (enrollment.phase === "terminal") code = null
    else code = { ...code, state: "used" }
  }
  return {
    ...state,
    pending: null,
    code,
    waiting: waitingAfter(state.waiting, enrollment, undefined),
  }
}

function answeredSetLinking(
  state: LinkedDevicesState,
  pending: Extract<PendingRequest, { kind: "setLinking" }>,
  outcome: Outcome<LinkingChange>,
): LinkedDevicesState {
  if (!outcome.ok && outcome.failure.kind === "unanswered")
    return {
      ...state,
      pending: null,
      switching: {
        enabled: pending.enabled,
        dropped: state.connection === "unreachable",
        confirmed: false,
      },
      linkingNotice: null,
    }
  if (!outcome.ok)
    return begin(
      {
        ...state,
        pending: null,
        linkingNotice:
          outcome.failure.kind === "busy" ? "linkingBusy" : outcome.failure.kind,
      },
      { kind: "read" },
      state.notice,
    )
  if (outcome.value.applies === "restarting")
    return {
      ...state,
      pending: null,
      switching: { enabled: pending.enabled, dropped: false, confirmed: true },
      linkingNotice: "restarting",
    }
  return begin(
    { ...state, pending: null, linkingNotice: null },
    { kind: "read" },
    state.notice,
  )
}

function answered(
  state: LinkedDevicesState,
  seq: number,
  outcome: Outcome<unknown>,
): LinkedDevicesState {
  const pending = state.pending
  if (pending === null || pending.seq !== seq) return state
  switch (pending.kind) {
    case "read":
      return continuePairing(answeredRead(state, pending, outcome as Outcome<ReadValue>))
    case "create":
    case "refresh":
      return answeredCreate(state, outcome as Outcome<CreatedCode>)
    case "cancel":
      if (!outcome.ok) return failed(state, outcome.failure, { thenRead: true })
      return begin(
        {
          ...state,
          pending: null,
          code: state.code?.invitationId === pending.invitationId ? null : state.code,
          hiddenInvitation:
            state.hiddenInvitation === pending.invitationId
              ? null
              : state.hiddenInvitation,
        },
        { kind: "read" },
        null,
      )
    case "approve":
      return answeredApprove(state, outcome as Outcome<Approval>)
    case "deny":
      if (!outcome.ok) return failed(state, outcome.failure, { thenRead: true })
      return begin(
        {
          ...state,
          pending: null,
          waiting: state.waiting.filter(
            (row) => row.invitationId !== pending.invitationId,
          ),
          code: state.code?.invitationId === pending.invitationId ? null : state.code,
        },
        { kind: "read" },
        null,
      )
    case "status":
      if (!outcome.ok)
        return {
          ...state,
          pending: null,
          notice:
            state.notice?.from === "action"
              ? state.notice
              : said(outcome.failure.kind, "read"),
        }
      return applyStatus(state, outcome.value as Enrollment)
    case "setLinking":
      return answeredSetLinking(state, pending, outcome as Outcome<LinkingChange>)
    case "revoke":
      if (!outcome.ok) {
        const asked = { ...state, confirmRevoke: null }
        if (outcome.failure.kind === "unanswered")
          return begin(asked, { kind: "read" }, said("revokeUncertain", "action"))
        return failed(asked, outcome.failure, { thenRead: true })
      }
      return begin(
        { ...state, pending: null, confirmRevoke: null },
        { kind: "read" },
        said("revoked", "action"),
      )
  }
}

export function linkedDevicesReducer(
  state: LinkedDevicesState,
  event: LinkedDevicesEvent,
): LinkedDevicesState {
  switch (event.type) {
    case "connected": {
      const back =
        state.connection === "unreachable" &&
        (state.linkingNotice === "stalled" || state.linkingNotice === "unconfirmed")
      const next: LinkedDevicesState = {
        ...state,
        connection: "connected",
        linkingNotice: back ? null : state.linkingNotice,
      }
      return next.pending === null ? begin(next, { kind: "read" }, null) : next
    }
    case "unreachable":
      return {
        ...state,
        connection: "unreachable",
        switching: state.switching && { ...state.switching, dropped: true },
        notice:
          state.notice?.from === "action" ? state.notice : said("unreachable", "read"),
      }
    case "answered":
      return answered(state, event.seq, event.outcome)
    case "pair":
      if (state.linking === "off" && canToggle(state))
        return begin(
          { ...state, linkingNotice: null, pairAfterLinking: true },
          { kind: "setLinking", enabled: true },
          state.notice,
        )
      if (!canPair(state)) return state
      return begin(state, { kind: "create" }, null)
    case "cancel": {
      const invitationId = openInvitation(state)
      if (
        !canCancel(state) ||
        invitationId === null ||
        event.invitationId !== invitationId
      )
        return state
      return begin(state, { kind: "cancel", invitationId }, null)
    }
    case "refresh": {
      const invitationId = openInvitation(state)
      if (!canReplace(state) || invitationId === null) return state
      return begin(state, { kind: "refresh", invitationId }, null)
    }
    case "approve": {
      const device = state.waiting.find((row) => row.invitationId === event.invitationId)
      if (
        !canAct(state) ||
        !device ||
        !approvable(device) ||
        device.deviceKey === undefined
      )
        return state
      return begin(
        state,
        {
          kind: "approve",
          invitationId: device.invitationId,
          deviceKey: device.deviceKey,
        },
        null,
      )
    }
    case "deny": {
      const device = state.waiting.find((row) => row.invitationId === event.invitationId)
      if (!canAct(state) || !device) return state
      return begin(state, { kind: "deny", invitationId: device.invitationId }, null)
    }
    case "expired":
      if (!canAct(state) || state.code?.state !== "open") return state
      return begin(
        state,
        { kind: "status", invitationId: state.code.invitationId },
        state.notice,
      )
    case "askRevoke":
      if (
        !canAct(state) ||
        !state.devices.some((device) => device.credentialId === event.credentialId)
      )
        return state
      return { ...state, confirmRevoke: event.credentialId, notice: null }
    case "cancelRevoke":
      if (busy(state)) return state
      return { ...state, confirmRevoke: null }
    case "confirmRevoke": {
      if (!canAct(state) || state.confirmRevoke === null) return state
      return begin(state, { kind: "revoke", credentialId: state.confirmRevoke }, null)
    }
    case "setLinking":
      if (!canToggle(state) || event.enabled === (state.linking === "on")) return state
      return begin(
        { ...state, linkingNotice: null, pairAfterLinking: false },
        { kind: "setLinking", enabled: event.enabled },
        state.notice,
      )
    case "switchStalled": {
      if (state.switching === null) return state
      if (
        state.switching.dropped &&
        state.connection === "connected" &&
        state.pending?.kind === "read"
      )
        return state
      const stalled: LinkedDevicesState = {
        ...state,
        switching: null,
        pairAfterLinking: false,
        linkingNotice: state.switching.confirmed ? "stalled" : "unconfirmed",
      }
      return stalled.connection === "connected" && stalled.pending === null
        ? begin(stalled, { kind: "read" }, stalled.notice)
        : stalled
    }
    case "poll":
      if (!canPoll(state)) return state
      if (state.linking === "on")
        return begin(state, { kind: "read", poll: true }, state.notice)
      return begin(state, { kind: "read" }, state.notice)
  }
}
