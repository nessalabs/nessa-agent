import { NESSA_CLOUD_POLL_MS } from "./gateway-defaults"
import {
  NessaCloudErrorCode,
  NessaCloudSignInCause,
  NessaCloudTier,
  failedRun,
  refusalAmong,
  refusalCode,
  type ClientGroups,
  type NessaCloudAccount,
  type NessaCloudDirectoryState,
  type NessaCloudStatus,
} from "@nessa/client/internal"

export type NessaCloudCalls = Pick<ClientGroups, "cloud">

const tierLabels: Record<NessaCloudTier, string> = {
  [NessaCloudTier.Free]: "Free",
  [NessaCloudTier.Pro]: "Pro",
  [NessaCloudTier.Max]: "Max",
  [NessaCloudTier.Custom]: "Custom",
}

const signInFailures: Record<NessaCloudSignInCause, string> = {
  [NessaCloudSignInCause.Denied]: "Sign-in was cancelled in the browser.",
  [NessaCloudSignInCause.Expired]:
    "Sign-in timed out before the browser returned. Try again.",
  [NessaCloudSignInCause.Rejected]:
    "Nessa Cloud could not verify the sign-in response. Try again.",
  [NessaCloudSignInCause.VaultLocked]:
    "Nessa was locked before sign-in finished. Unlock Nessa and try again.",
  [NessaCloudSignInCause.NessaCloudUnreachable]:
    "Nessa could not reach Nessa Cloud. Check your connection and try again.",
  [NessaCloudSignInCause.SignedOutByNessaCloud]:
    "This computer was removed from your Nessa Cloud account. Sign in again to use it.",
  [NessaCloudSignInCause.NessaCloudStorageUnavailable]:
    "Nessa could not save the Nessa Cloud connection in your vault.",
  [NessaCloudSignInCause.NessaCloudAuditUnavailable]:
    "Nessa could not record the sign-in audit entry.",
}

const refusals: Record<NessaCloudErrorCode, string> = {
  [NessaCloudErrorCode.VaultLocked]:
    "Unlock Nessa to change your Nessa Cloud connection.",
  [NessaCloudErrorCode.CloudNotSetUp]: "Nessa Cloud is not configured on this gateway.",
  [NessaCloudErrorCode.Unavailable]:
    "Nessa could not reach your encrypted vault. Try again.",
  [NessaCloudErrorCode.AuditUnavailable]:
    "Nessa could not record this account change. Try again.",
  [NessaCloudErrorCode.CloudSignInUnavailable]:
    "Nessa could not open a local sign-in callback on this Mac.",
}

export function tierLabel(tier: `${NessaCloudTier}`): string {
  return Object.hasOwn(tierLabels, tier) ? tierLabels[tier] : "Free"
}

export function accountLabel(account: NessaCloudAccount): string {
  return account.name ?? account.email ?? account.account
}

export function nessaCloudSignInFailureText(
  cause: NessaCloudSignInCause | undefined,
): string {
  if (cause !== undefined && Object.hasOwn(signInFailures, cause)) {
    return signInFailures[cause]
  }
  return signInFailures[NessaCloudSignInCause.Rejected]
}

export function nessaCloudErrorText(
  refusal: NessaCloudErrorCode | undefined,
  fallback: string,
): string {
  if (refusal !== undefined && Object.hasOwn(refusals, refusal)) {
    return refusals[refusal]
  }
  return fallback
}

export interface NessaCloudProblem {
  readonly text: string
  readonly runId?: string | undefined
}

export const noNessaCloudProblem: NessaCloudProblem = { text: "" }

const cloudRefusal = refusalAmong(NessaCloudErrorCode)

export function nessaCloudProblem(cause: unknown, fallback: string): NessaCloudProblem {
  const isMalformed = refusalCode(cause) === "invalid_request"
  return {
    text: isMalformed
      ? "The gateway did not understand the request."
      : nessaCloudErrorText(cloudRefusal(cause), fallback),
    runId: failedRun(cause),
  }
}

export const nessaCloudSignInElsewhere = "A sign-in started somewhere else is waiting"

export function nessaCloudDetail(
  status: NessaCloudStatus | undefined,
  unread: boolean,
  defaultDetail: string,
  plan?: string,
): string {
  if (unread) return defaultDetail
  if (status === undefined) return "Checking…"
  if (status.state === "locked") {
    return "Locked"
  }
  if (status.signIn?.state === "waiting") {
    if (status.signIn.url === undefined) return `${nessaCloudSignInElsewhere}.`
    return "Finish in your browser."
  }
  if (status.state === "connected" && status.account) {
    const account = `Connected as ${accountLabel(status.account)}`
    return plan === undefined ? account : `${account} · ${plan}`
  }
  return defaultDetail
}

const notListedText: Record<
  NonNullable<NessaCloudDirectoryState["reason"]>,
  string | null
> = {
  linkingOff: null,
  noRelay: null,
  failed: "Couldn’t list this Mac. Nessa will try again.",
  pending: null,
}

export function nessaCloudDirectoryText(
  status: NessaCloudStatus | undefined,
): string | null {
  const directory = status?.state === "connected" ? status.directory : undefined
  if (directory === undefined) return null
  if (directory.state === "listed") return null
  const reason = directory.reason
  return reason !== undefined && Object.hasOwn(notListedText, reason)
    ? notListedText[reason]
    : null
}

export interface NessaCloudGateway {
  read(): Promise<NessaCloudStatus>
  signIn(): Promise<NessaCloudStatus>
  cancelSignIn(): Promise<NessaCloudStatus>
  disconnect(): Promise<NessaCloudStatus>
  open(url: string): void
  readonly pollMs: number
}

export function nessaCloudGateway(
  connected: () => Promise<NessaCloudCalls>,
  open: (url: string) => void,
  pollMs = NESSA_CLOUD_POLL_MS,
  listening: () => (status: NessaCloudStatus) => void = () => () => {},
): NessaCloudGateway {
  const told = async (
    ask: (cloud: NessaCloudCalls["cloud"]) => Promise<NessaCloudStatus>,
  ) => {
    const hear = listening()
    const status = await ask((await connected()).cloud)
    hear(status)
    return status
  }
  return {
    read: () => told((cloud) => cloud.getStatus()),
    signIn: () => told((cloud) => cloud.signIn()),
    cancelSignIn: () => told((cloud) => cloud.cancelSignIn()),
    disconnect: () => told((cloud) => cloud.disconnect()),
    open,
    pollMs,
  }
}
