import {
  AccountKeyErrorCode,
  AccountKeyState,
  failedRun,
  refusalAmong,
  refusalCode,
  type AccountApproval,
  type AccountDevice,
  type ClientGroups,
} from "@nessa/client/internal"
import type { AccountKeySource, UsageSource } from "../../application/ports"
import type { AccountKeyStanding, KeyDevice, KeyRequest } from "../../model/account-key"
import {
  CloudRefused,
  inRun,
  mayHaveHappened,
  refusalOf,
  type CloudRefusal,
} from "../../model/refusal"

const accountKeyRefusal = refusalAmong(AccountKeyErrorCode)

export const askedPollMs = 3_000
export const quietPollMs = 30_000
export const slowestPollMs = 300_000
const mostPages = 20

type Answer = AccountKeyStanding | CloudRefused
type Api = ClientGroups["cloud"]

export function gatewayAccountKey({
  connected,
  returns,
  visible,
  after,
}: {
  connected: () => Promise<Pick<ClientGroups, "cloud">>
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
      return await run((await connected()).cloud)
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
      await ask(
        async (api) => {
          const { send } = await import("./account-key-changes")
          return send(api, requestId, change)
        },
        {
          kind: ["use_recovery_code", "replace_code", "remove_device"].includes(
            change.kind,
          )
            ? "wrong_code"
            : "not_allowed",
        },
      )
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
    answer.kind === "waiting" ||
    (answer.kind === "open" && (answer.requests.length > 0 || answer.numberPending))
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
  return JSON.stringify(
    answer instanceof CloudRefused
      ? { ...answer.refusal, runId: undefined }
      : { ...answer, numberPending: undefined },
  )
}

async function standingOf(api: Api): Promise<AccountKeyStanding> {
  const { state, serverAccess, request, version, newCodeWaiting, nessaHelps } =
    await api.getAccountKeyStatus()
  const help = nessaHelps === undefined ? {} : { nessaHelps }
  switch (state) {
    case AccountKeyState.None:
      return { kind: "none", ...help }
    case AccountKeyState.Missing:
      if (version === undefined) throw new CloudRefused({ kind: "malformed" })
      return { kind: "locked", version, devices: [], ...help }
    case AccountKeyState.Waiting:
      if (!request || version === undefined) throw new CloudRefused({ kind: "malformed" })
      return {
        kind: "waiting",
        version,
        requestId: request.approvalId,
        devices: [],
        ...(request.number === undefined ? {} : { number: request.number }),
        confirmed: request.confirmed,
        until: request.expiresAtMs,
        ...help,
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
        ...(await askingOf(api)),
        ...(newCodeWaiting ? { codeWaits: true } : {}),
        ...help,
      }
    case AccountKeyState.Replaced:
      if (version === undefined) throw new CloudRefused({ kind: "malformed" })
      return { kind: "replaced", version }
    default:
      throw new CloudRefused({ kind: "malformed" })
  }
}

async function askingOf(
  api: Api,
): Promise<{ requests: readonly KeyRequest[]; numberPending?: true }> {
  let pending = false
  const all = await everyPage(async (after) => {
    const {
      items: approvals,
      next,
      numberPending,
    } = await api.listAccountKeyApprovals(after === undefined ? {} : { after: after })
    pending ||= numberPending === true
    return { rows: approvals.map(requestOf), next }
  })
  return {
    requests: [...new Map(all.map((each) => [each.requestId, each])).values()],
    ...(pending ? { numberPending: true } : {}),
  }
}

async function devicesOf(api: Api): Promise<readonly KeyDevice[]> {
  const all = await everyPage(async (after) => {
    const { items: devices, next } = await api.listAccountKeyDevices(
      after === undefined ? {} : { after: after },
    )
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
    kind: device.kind,
    here: device.thisDevice,
    ...(device.opens === undefined ? {} : { opens: device.opens }),
    signedIn: device.signedIn,
    ...(device.letInByNessaAtMs === undefined
      ? {}
      : { nessaLetInAt: device.letInByNessaAtMs }),
  }
}

function requestOf(approval: AccountApproval): KeyRequest {
  return {
    requestId: approval.approvalId,
    name: approval.deviceName,
    number: approval.number,
    at: approval.askedAtMs,
    until: approval.expiresAtMs,
  }
}

const refusals: Readonly<Record<AccountKeyErrorCode, CloudRefusal>> = {
  [AccountKeyErrorCode.NotSupported]: { kind: "not_available" },
  [AccountKeyErrorCode.VaultLocked]: { kind: "locked" },
  [AccountKeyErrorCode.CloudNotSetUp]: { kind: "not_available" },
  [AccountKeyErrorCode.CloudNotConnected]: { kind: "signed_out" },
  [AccountKeyErrorCode.CloudUnreachable]: { kind: "unavailable" },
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
  [AccountKeyErrorCode.NessaCannotHelp]: { kind: "changed_since" },
  [AccountKeyErrorCode.NotConfirmed]: { kind: "not_allowed" },
  [AccountKeyErrorCode.RequestReused]: { kind: "not_allowed" },
  [AccountKeyErrorCode.Unavailable]: { kind: "unavailable" },
  [AccountKeyErrorCode.AuditUnavailable]: { kind: "unavailable" },
}

function refusalFrom(cause: unknown, invalid: CloudRefusal): CloudRefusal {
  const code = accountKeyRefusal(cause)
  const refusal = code === undefined ? sharedRefusal(cause, invalid) : refusals[code]
  return refusal.kind === "not_your_account" ? refusal : inRun(refusal, failedRun(cause))
}

function sharedRefusal(cause: unknown, invalid: CloudRefusal): CloudRefusal {
  switch (refusalCode(cause)) {
    case "not_allowed":
      return { kind: "not_your_account" }
    case "invalid_request":
      return invalid
    case "busy":
      return { kind: "unavailable" }
    default:
      return { kind: "unanswered" }
  }
}
