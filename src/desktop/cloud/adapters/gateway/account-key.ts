import {
  AccountDeviceKind,
  AccountKeyErrorCode,
  AccountKeyState,
  NessaAccountKeyError,
  type AccountApproval,
  type AccountDevice,
  type AccountKeyApi,
} from "@nessa/client"
import type { AccountKeySource, UsageSource } from "../../application/ports"
import type {
  AccountKeyChange,
  AccountKeyStanding,
  KeyDevice,
  KeyRequest,
} from "../../model/account-key"
import {
  CloudRefused,
  mayHaveHappened,
  refusalOf,
  type CloudRefusal,
} from "../../model/refusal"

export interface CloudAccountKeyClient {
  readonly accountKey?: AccountKeyApi
}

export const askedPollMs = 3_000
export const quietPollMs = 30_000
export const slowestPollMs = 300_000
const mostPages = 20

type Answer = AccountKeyStanding | CloudRefused
type Api = NonNullable<CloudAccountKeyClient["accountKey"]>

export function gatewayAccountKey({
  connected,
  returns,
  visible,
  after,
}: {
  connected: () => Promise<CloudAccountKeyClient>
  returns: readonly UsageSource["follow"][]
  visible: () => boolean
  after: (ms: number, run: () => void) => () => void
}): AccountKeySource {
  const followers = new Set<() => void>()
  let asked = 0
  let heard: { asked: number; answer: Answer | undefined } = {
    asked: 0,
    answer: undefined,
  }
  let pace: Pace = quiet
  let stop = () => {}
  let waitAgain = () => {}

  const ask = async <T>(
    run: (api: Api) => Promise<T>,
    invalid: CloudRefusal,
  ): Promise<T> => {
    try {
      const { accountKey } = await connected()
      if (!accountKey) throw new CloudRefused({ kind: "not_available" })
      return await run(accountKey)
    } catch (cause) {
      throw cause instanceof CloudRefused
        ? cause
        : new CloudRefused(refusalFrom(cause, invalid))
    }
  }
  const hears = (mine: number, answer: Answer): Answer => {
    if (heard.answer !== undefined && mine < heard.asked) return heard.answer
    const before = heard.answer
    const changed = before !== undefined && said(before) !== said(answer)
    heard = { asked: mine, answer }
    const waited = pollAfterMs(pace)
    pace = paceAfter(pace, answer, changed)
    if (pollAfterMs(pace) !== waited) waitAgain()
    if (changed) for (const tell of [...followers]) tell()
    return answer
  }
  const standing = async () => {
    const mine = ++asked
    const answer = hears(
      mine,
      await ask(standingOf, { kind: "malformed" }).catch(
        (cause: unknown) => new CloudRefused(refusalOf(cause)),
      ),
    )
    if (answer instanceof CloudRefused) throw answer
    return answer
  }

  const watch = () => {
    let live = true
    let stopTimer = () => {}
    let looking = false
    const wait = () => {
      stopTimer()
      if (live) stopTimer = after(pollAfterMs(pace), () => (visible() ? look() : wait()))
    }
    const look = () => {
      if (!live || looking) return
      looking = true
      void standing()
        .catch(() => undefined)
        .finally(() => {
          looking = false
          wait()
        })
    }
    const stopReturns = returns.map((follow) => follow(look))
    waitAgain = () => {
      if (!looking) wait()
    }
    wait()
    stop = () => {
      live = false
      waitAgain = () => {}
      stopTimer()
      stopReturns.forEach((stopReturn) => stopReturn())
    }
  }

  const follow = (changed: () => void) => {
    const tell = () => changed()
    followers.add(tell)
    if (followers.size === 1) watch()
    return () => {
      if (followers.delete(tell) && followers.size === 0) stop()
    }
  }

  return {
    standing,
    devices: () => ask(devicesOf, { kind: "malformed" }),
    change: async (requestId, change) => {
      await ask((api) => send(api, requestId, change), {
        kind: ["use_recovery_code", "replace_code", "remove_device"].includes(change.kind)
          ? "wrong_code"
          : "not_allowed",
      })
    },
    follow,
    followDevices: (changed) => {
      let stopTimer = () => {}
      const wait = () => {
        stopTimer = after(quietPollMs, () => {
          wait()
          if (visible()) changed()
        })
      }
      const stops = [follow(changed), ...returns.map((returned) => returned(changed))]
      wait()
      return () => {
        stopTimer()
        stops.forEach((stopOne) => stopOne())
      }
    },
  }
}

export function pageShown(
  page: Pick<Document, "addEventListener" | "removeEventListener" | "visibilityState">,
): UsageSource["follow"] {
  return (changed) => {
    const look = () => {
      if (page.visibilityState === "visible") changed()
    }
    page.addEventListener("visibilitychange", look)
    return () => page.removeEventListener("visibilitychange", look)
  }
}

interface Pace {
  readonly awaits: "someone" | "keys" | "nothing"
  readonly same: number
  readonly failures: number
}

const quiet: Pace = { awaits: "nothing", same: 0, failures: 0 }

function paceAfter(pace: Pace, answer: Answer, changed: boolean): Pace {
  if (answer instanceof CloudRefused)
    return mayHaveHappened(answer.refusal)
      ? { ...pace, failures: pace.failures + 1 }
      : quiet
  const awaits =
    answer.kind === "waiting" || (answer.kind === "open" && answer.requests.length > 0)
      ? "someone"
      : answer.kind === "open" && answer.servers === "changing"
        ? "keys"
        : "nothing"
  const same = changed || awaits !== pace.awaits ? 0 : pace.same + 1
  return { awaits, same, failures: 0 }
}

function pollAfterMs({ awaits, same, failures }: Pace): number {
  const rested =
    awaits === "someone"
      ? askedPollMs
      : awaits === "keys"
        ? Math.min(askedPollMs * 2 ** same, quietPollMs)
        : quietPollMs
  return Math.min(rested * 2 ** failures, slowestPollMs)
}

function said(answer: Answer): string {
  return JSON.stringify(answer instanceof CloudRefused ? answer.refusal : answer)
}

async function standingOf(api: Api): Promise<AccountKeyStanding> {
  const { state, serverAccess, request, version, newCodeWaiting } = await api.status()
  switch (state) {
    case AccountKeyState.None:
      return { kind: "none" }
    case AccountKeyState.Missing:
      return { kind: "locked", devices: [] }
    case AccountKeyState.Waiting:
      if (!request) throw new CloudRefused({ kind: "malformed" })
      return {
        kind: "waiting",
        requestId: request.approvalId,
        devices: [],
        ...(request.number === undefined ? {} : { number: request.number }),
        confirmed: request.confirmed,
        until: request.expiresAt,
      }
    case AccountKeyState.Ready:
    case AccountKeyState.Changing:
      return {
        kind: "open",
        servers: serverAccess
          ? "servers"
          : state === AccountKeyState.Changing
            ? "changing"
            : "only_me",
        requests: await requestsOf(api),
        ...(newCodeWaiting ? { codeWaits: true } : {}),
      }
    case AccountKeyState.Replaced:
      if (version === undefined) throw new CloudRefused({ kind: "malformed" })
      return { kind: "replaced", version }
    default:
      throw new CloudRefused({ kind: "malformed" })
  }
}

async function requestsOf(api: Api): Promise<readonly KeyRequest[]> {
  const all = await everyPage(async (after) => {
    const { approvals, next } = await api.approvals(after)
    return { rows: approvals.map(requestOf), next }
  })
  return [...new Map(all.map((each) => [each.requestId, each])).values()]
}

async function devicesOf(api: Api): Promise<readonly KeyDevice[]> {
  const all = await everyPage(async (after) => {
    const { devices, next } = await api.devices(after)
    return { rows: devices.map(deviceOf), next }
  })
  return [...new Map(all.map((each) => [each.deviceId, each])).values()]
}

async function everyPage<T>(
  read: (after: string | undefined) => Promise<{ rows: readonly T[]; next?: string }>,
): Promise<readonly T[]> {
  const all: T[] = []
  let next: string | undefined
  for (let page = 0; page < mostPages; page += 1) {
    const answer = await read(next)
    all.push(...answer.rows)
    next = answer.next
    if (next === undefined) break
  }
  return all
}

function deviceOf(device: AccountDevice): KeyDevice {
  return {
    deviceId: device.deviceId,
    name: device.name,
    kind: device.kind === AccountDeviceKind.Server ? "server" : "computer",
    here: device.thisDevice,
  }
}

function requestOf(approval: AccountApproval): KeyRequest {
  return {
    requestId: approval.approvalId,
    name: approval.deviceName,
    number: approval.number,
    at: approval.askedAt,
    until: approval.expiresAt,
  }
}

function send(api: Api, requestId: string, change: AccountKeyChange): Promise<unknown> {
  switch (change.kind) {
    case "create":
      return api.create({ requestId })
    case "ask_devices":
      return api.requestApproval({ requestId })
    case "confirm":
      return api.confirmRequest({
        requestId,
        approvalId: change.requestId,
        number: change.number,
      })
    case "stop_asking":
      return api.cancelRequest({ requestId })
    case "use_recovery_code":
      return api.recover({ requestId, recoveryCode: change.code })
    case "accept_replaced":
      return api.acceptReplaced({ requestId, version: change.version })
    case "replace_code":
      return api.replaceCode({
        requestId,
        ...(change.old === "lost" ? {} : { code: change.old.typed }),
      })
    case "approve":
      return api.approve({
        requestId,
        approvalId: change.requestId,
        number: change.number,
      })
    case "turn_away":
      return api.deny({ requestId, approvalId: change.requestId })
    case "remove_device":
      return api.removeDevice({ requestId, deviceId: change.deviceId, code: change.code })
    case "let_servers_unlock":
      return api.setServerAccess({ requestId, on: true, confirmed: change.understood })
    case "stop_servers":
      return api.setServerAccess({ requestId, on: false, confirmed: false })
  }
}

const refusals: Readonly<
  Record<Exclude<AccountKeyErrorCode, "invalid_request">, CloudRefusal>
> = {
  [AccountKeyErrorCode.NotAvailableYet]: { kind: "not_available" },
  [AccountKeyErrorCode.VaultLocked]: { kind: "locked" },
  [AccountKeyErrorCode.NessaCloudNotConfigured]: { kind: "not_available" },
  [AccountKeyErrorCode.NessaCloudNotConnected]: { kind: "signed_out" },
  [AccountKeyErrorCode.NessaCloudUpstreamUnavailable]: { kind: "unavailable" },
  [AccountKeyErrorCode.AccountKeyExists]: { kind: "changed_since" },
  [AccountKeyErrorCode.AccountKeyMissing]: { kind: "changed_since" },
  [AccountKeyErrorCode.ApprovalNotFound]: { kind: "gone" },
  [AccountKeyErrorCode.ApprovalNumberWrong]: { kind: "wrong_code" },
  [AccountKeyErrorCode.RecoveryCodeMissing]: { kind: "recovery_code_missing" },
  [AccountKeyErrorCode.RecoveryCodeWrong]: { kind: "wrong_code" },
  [AccountKeyErrorCode.RecoveryCodeNeeded]: { kind: "recovery_code_needed" },
  [AccountKeyErrorCode.AccountKeyReplaced]: { kind: "changed_since" },
  [AccountKeyErrorCode.DeviceNotFound]: { kind: "gone" },
  [AccountKeyErrorCode.LastDevice]: { kind: "not_allowed" },
  [AccountKeyErrorCode.NotConfirmed]: { kind: "not_allowed" },
  [AccountKeyErrorCode.RequestConflict]: { kind: "not_allowed" },
  [AccountKeyErrorCode.AccountKeyStorageUnavailable]: { kind: "unavailable" },
  [AccountKeyErrorCode.AccountKeyAuditUnavailable]: { kind: "unavailable" },
}

function refusalFrom(cause: unknown, invalid: CloudRefusal): CloudRefusal {
  const code = cause instanceof NessaAccountKeyError ? cause.refusal : undefined
  if (code === undefined) return { kind: "unanswered" }
  return code === AccountKeyErrorCode.InvalidRequest ? invalid : refusals[code]
}
