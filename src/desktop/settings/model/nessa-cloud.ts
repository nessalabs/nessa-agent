export type NessaCloudProviderId = "google" | "apple" | "github" | "email"
export type NessaCloudPlanTier = "free" | "pro" | "max" | "custom"

export interface NessaCloudAccountSummary {
  readonly userId: string
  readonly username?: string
  readonly email?: string
  readonly tier: NessaCloudPlanTier
  readonly expiresAt: number
}

export interface NessaCloudSignInSummary {
  readonly state: "waiting" | "failed"
  readonly url?: string
  readonly provider?: NessaCloudProviderId
  readonly cause?: string
}

export interface NessaCloudView {
  readonly state: "locked" | "disconnected" | "connected"
  readonly account?: NessaCloudAccountSummary
  readonly signIn?: NessaCloudSignInSummary
}

export interface NessaCloudProviderOption {
  readonly id: NessaCloudProviderId
  readonly label: string
  readonly shortLabel: string
}

export const NESSA_CLOUD_PROVIDERS: readonly NessaCloudProviderOption[] = [
  { id: "google", label: "Continue with Google", shortLabel: "Google" },
  { id: "apple", label: "Continue with Apple", shortLabel: "Apple" },
  { id: "github", label: "Continue with GitHub", shortLabel: "GitHub" },
  { id: "email", label: "Continue with email", shortLabel: "email" },
]

export function tierLabel(tier: NessaCloudPlanTier): string {
  switch (tier) {
    case "free":
      return "Free"
    case "pro":
      return "Pro"
    case "max":
      return "Max"
    case "custom":
      return "Custom"
  }
}

export function accountLabel(account: NessaCloudAccountSummary): string {
  return account.username ?? account.email ?? account.userId
}

export function providerShortLabel(provider: NessaCloudProviderId | undefined): string {
  const match = NESSA_CLOUD_PROVIDERS.find((option) => option.id === provider)
  return match ? match.shortLabel : "your browser"
}

export function nessaCloudSignInFailureText(cause: string | undefined): string {
  switch (cause) {
    case "denied":
      return "Sign-in was cancelled in the browser."
    case "expired":
      return "Sign-in timed out before the browser returned. Try again."
    case "vault_locked":
      return "Nessa was locked before sign-in finished. Unlock Nessa and try again."
    case "nessa_cloud_storage_unavailable":
      return "Nessa could not save the Nessa Cloud connection in your vault."
    case "nessa_cloud_audit_unavailable":
      return "Nessa could not record the sign-in audit entry."
    case "rejected":
    default:
      return "Nessa Cloud could not verify the sign-in response. Try again."
  }
}

export function nessaCloudErrorText(
  refusal: string | undefined,
  fallback: string,
): string {
  switch (refusal) {
    case "vault_locked":
      return "Unlock Nessa to change your Nessa Cloud connection."
    case "nessa_cloud_not_configured":
      return "Nessa Cloud is not configured on this gateway."
    case "nessa_cloud_callback_unavailable":
      return "Nessa could not open a local sign-in callback on this Mac."
    case "nessa_cloud_storage_unavailable":
      return "Nessa could not reach your encrypted vault. Try again."
    case "nessa_cloud_audit_unavailable":
      return "Nessa could not record this account change. Try again."
    default:
      return fallback
  }
}

export function nessaCloudDetail(
  status: NessaCloudView | undefined,
  unread: boolean,
  defaultDetail: string,
): string {
  if (unread) return defaultDetail
  if (status === undefined) return "Checking…"
  if (status.state === "locked") {
    return "Unlock Nessa to read or change this connection."
  }
  if (status.signIn?.state === "waiting") {
    return status.signIn.provider
      ? `Finish signing in with ${providerShortLabel(status.signIn.provider)} in your browser.`
      : "Finish signing in in your browser."
  }
  if (status.state === "connected" && status.account) {
    return `Connected as ${accountLabel(status.account)} · ${tierLabel(status.account.tier)}`
  }
  return defaultDetail
}
