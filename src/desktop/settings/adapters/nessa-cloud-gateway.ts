import {
  NessaCloudAccountError,
  NessaCloudErrorCode,
  NessaCloudProvider,
  NessaCloudSignInCause,
  NessaCloudTier,
  type NessaCloudAccount,
  type NessaCloudApi,
  type NessaCloudDirectoryState,
  type NessaCloudStatus,
} from "@nessa/client"

export interface NessaCloudClient {
  readonly nessaCloud?: NessaCloudApi
}

function requireNessaCloud(client: NessaCloudClient): NessaCloudApi {
  if (!client.nessaCloud) {
    throw new Error("Nessa Cloud unavailable")
  }
  return client.nessaCloud
}

export interface NessaCloudProviderOption {
  readonly id: NessaCloudProvider
  readonly label: string
  readonly shortLabel: string
}

export const NESSA_CLOUD_PROVIDERS: readonly NessaCloudProviderOption[] = [
  {
    id: NessaCloudProvider.Google,
    label: "Continue with Google",
    shortLabel: "Google",
  },
  {
    id: NessaCloudProvider.Apple,
    label: "Continue with Apple",
    shortLabel: "Apple",
  },
  {
    id: NessaCloudProvider.Github,
    label: "Continue with GitHub",
    shortLabel: "GitHub",
  },
  {
    id: NessaCloudProvider.Email,
    label: "Continue with email",
    shortLabel: "email",
  },
]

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
  [NessaCloudSignInCause.NessaCloudStorageUnavailable]:
    "Nessa could not save the Nessa Cloud connection in your vault.",
  [NessaCloudSignInCause.NessaCloudAuditUnavailable]:
    "Nessa could not record the sign-in audit entry.",
}

const refusals: Record<NessaCloudErrorCode, string> = {
  [NessaCloudErrorCode.VaultLocked]:
    "Unlock Nessa to change your Nessa Cloud connection.",
  [NessaCloudErrorCode.NessaCloudNotConfigured]:
    "Nessa Cloud is not configured on this gateway.",
  [NessaCloudErrorCode.InvalidRequest]: "The gateway did not understand the request.",
  [NessaCloudErrorCode.NessaCloudStorageUnavailable]:
    "Nessa could not reach your encrypted vault. Try again.",
  [NessaCloudErrorCode.NessaCloudAuditUnavailable]:
    "Nessa could not record this account change. Try again.",
  [NessaCloudErrorCode.NessaCloudCallbackUnavailable]:
    "Nessa could not open a local sign-in callback on this Mac.",
}

export function tierLabel(tier: `${NessaCloudTier}`): string {
  return Object.hasOwn(tierLabels, tier) ? tierLabels[tier] : "Free"
}

export function accountLabel(account: NessaCloudAccount): string {
  return account.username ?? account.email ?? account.userId
}

export function providerShortLabel(provider: NessaCloudProvider | undefined): string {
  const match = NESSA_CLOUD_PROVIDERS.find((option) => option.id === provider)
  return match ? match.shortLabel : "your browser"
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

const outages: Readonly<Record<NessaCloudErrorCode, boolean>> = {
  [NessaCloudErrorCode.VaultLocked]: false,
  [NessaCloudErrorCode.NessaCloudNotConfigured]: false,
  [NessaCloudErrorCode.InvalidRequest]: false,
  [NessaCloudErrorCode.NessaCloudStorageUnavailable]: true,
  [NessaCloudErrorCode.NessaCloudAuditUnavailable]: true,
  [NessaCloudErrorCode.NessaCloudCallbackUnavailable]: true,
}

export function nessaCloudProblem(cause: unknown, fallback: string): NessaCloudProblem {
  if (!(cause instanceof NessaCloudAccountError)) return { text: fallback }
  const { refusal, runId } = cause
  const text = nessaCloudErrorText(refusal, fallback)
  return refusal === undefined || outages[refusal] ? { text, runId } : { text }
}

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
    return status.signIn.provider
      ? `Finish signing in with ${providerShortLabel(status.signIn.provider)} in your browser.`
      : "Finish signing in in your browser."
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
  signIn(provider?: NessaCloudProvider): Promise<NessaCloudStatus>
  cancelSignIn(): Promise<NessaCloudStatus>
  disconnect(): Promise<NessaCloudStatus>
  open(url: string): void
  readonly pollMs: number
}

export function nessaCloudGateway(
  connected: () => Promise<NessaCloudClient>,
  open: (url: string) => void,
  pollMs = 2000,
): NessaCloudGateway {
  return {
    read: async () => requireNessaCloud(await connected()).status(),
    signIn: async (provider) =>
      requireNessaCloud(await connected()).signIn(provider ? { provider } : undefined),
    cancelSignIn: async () => requireNessaCloud(await connected()).cancelSignIn(),
    disconnect: async () => requireNessaCloud(await connected()).disconnect(),
    open,
    pollMs,
  }
}
