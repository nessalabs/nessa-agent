import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksError,
  NessaCloudHooksErrorCode,
  NessaCloudHooksStreamState,
  type NessaCloudDeadLettersResult,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
  type NessaCloudHooksApi,
  type NessaCloudHooksListResult,
  type NessaCloudHooksQuotaResult,
} from "@nessa/client"
import nessaCloudDefaults from "../../../../protocol/defaults/nessa-cloud.json"
import { tierLabel, type NessaCloudProblem } from "./nessa-cloud-gateway"

export const NESSA_CLOUD_WEB_ORIGIN = nessaCloudDefaults.webUrl.replace(/\/+$/, "")

export function githubAppConnectUrl(hookUrl: string, alreadyConnected: boolean): string {
  const path = alreadyConnected ? "/integrations/github" : "/api/github/install"
  return `${NESSA_CLOUD_WEB_ORIGIN}${path}?hookUrl=${encodeURIComponent(hookUrl)}`
}

export interface NessaCloudWebhooksClient {
  readonly nessaCloudHooks?: NessaCloudHooksApi
}

function requireWebhooks(client: NessaCloudWebhooksClient): NessaCloudHooksApi {
  if (!client.nessaCloudHooks) {
    throw new Error("Nessa Cloud webhooks unavailable")
  }
  return client.nessaCloudHooks
}

export interface WebhookProviderPreset {
  readonly id: NessaCloudHookProvider
  readonly label: string
  readonly signatureHeader: string
  readonly instructions: string
}

export const WEBHOOK_PROVIDER_PRESETS: readonly WebhookProviderPreset[] = [
  {
    id: NessaCloudHookProvider.GithubApp,
    label: "GitHub App (Nessa Cloud)",
    signatureHeader: "X-Nessa-Cloud-Signature",
    instructions:
      "Connect GitHub at cloud.nessalabs.ai/integrations/github and paste this webhook URL — Nessa Cloud signs and forwards CI failures automatically.",
  },
  {
    id: NessaCloudHookProvider.Github,
    label: "GitHub",
    signatureHeader: "X-Hub-Signature-256",
    instructions:
      "Paste the URL as Payload URL (application/json) and the signing secret under Secret in GitHub → Settings → Webhooks.",
  },
  {
    id: NessaCloudHookProvider.Linear,
    label: "Linear",
    signatureHeader: "Linear-Signature",
    instructions:
      "Paste the URL and signing secret in Linear → Settings → API → Webhooks.",
  },
  {
    id: NessaCloudHookProvider.Stripe,
    label: "Stripe",
    signatureHeader: "Stripe-Signature",
    instructions:
      "Send Stripe-Signature (t=<unix>,v1=<hmac>) signed with this secret, or bridge from your Stripe webhook forwarder.",
  },
  {
    id: NessaCloudHookProvider.Sentry,
    label: "Sentry",
    signatureHeader: "Sentry-Hook-Signature",
    instructions:
      "Paste the URL and client secret in your Sentry internal integration webhook settings.",
  },
  {
    id: NessaCloudHookProvider.Custom,
    label: "Custom HTTP",
    signatureHeader: "X-Nessa-Signature",
    instructions:
      "Send POST JSON with X-Nessa-Signature: sha256=<hmac-sha256-hex> (or t=<unix>,v1=<hmac>).",
  },
]

const providerLabels: Record<NessaCloudHookProvider, string> = {
  [NessaCloudHookProvider.GithubApp]: "GitHub App",
  [NessaCloudHookProvider.Github]: "GitHub",
  [NessaCloudHookProvider.Linear]: "Linear",
  [NessaCloudHookProvider.Stripe]: "Stripe",
  [NessaCloudHookProvider.Sentry]: "Sentry",
  [NessaCloudHookProvider.Custom]: "Custom HTTP",
}

const streamLabels: Record<NessaCloudHooksStreamState, string> = {
  [NessaCloudHooksStreamState.Idle]: "Idle",
  [NessaCloudHooksStreamState.Connecting]: "Connecting…",
  [NessaCloudHooksStreamState.Live]: "Listening for encrypted events",
  [NessaCloudHooksStreamState.Reconnecting]: "Reconnecting…",
}

const deadLetterReasons: Record<NessaCloudDeadLetterReason, string> = {
  [NessaCloudDeadLetterReason.UnknownHook]:
    "Webhook ID is no longer registered on this gateway.",
  [NessaCloudDeadLetterReason.UnknownKey]:
    "Encrypted with an unrecognized inbox public key.",
  [NessaCloudDeadLetterReason.DecryptionFailed]:
    "HPKE authenticity or decryption check failed.",
  [NessaCloudDeadLetterReason.InvalidEnvelope]:
    "Compressed envelope exceeded bounds or was malformed.",
  [NessaCloudDeadLetterReason.MissingSignature]:
    "Missing required provider signature header.",
  [NessaCloudDeadLetterReason.DuplicateSignature]:
    "Rejected ambiguous duplicate signature headers.",
  [NessaCloudDeadLetterReason.InvalidSignature]: "Webhook signature verification failed.",
  [NessaCloudDeadLetterReason.StaleTimestamp]:
    "Signature timestamp was outside the 5-minute replay window.",
  [NessaCloudDeadLetterReason.BudgetExceeded]:
    "Paused by per-hook turn budget (10 turns per 15 minutes).",
  [NessaCloudDeadLetterReason.UnauthorizedCreator]:
    "The credential that created this webhook is no longer authorized.",
  [NessaCloudDeadLetterReason.ConversationUnavailable]:
    "Target conversation was deleted or is no longer writable.",
}

const refusals: Record<NessaCloudHooksErrorCode, string> = {
  [NessaCloudHooksErrorCode.VaultLocked]:
    "Unlock Nessa to manage encrypted incoming webhooks.",
  [NessaCloudHooksErrorCode.NessaCloudNotConfigured]:
    "Nessa Cloud webhooks are not configured on this gateway.",
  [NessaCloudHooksErrorCode.NessaCloudNotConnected]:
    "Sign in to Nessa Cloud before creating webhooks.",
  [NessaCloudHooksErrorCode.NessaCloudTokenExpired]:
    "Your Nessa Cloud session expired. Sign in again from Accounts.",
  [NessaCloudHooksErrorCode.InvalidRequest]:
    "Check the webhook name and target conversation, then try again.",
  [NessaCloudHooksErrorCode.HookLimitReached]:
    "This gateway has reached its local webhook limit (100).",
  [NessaCloudHooksErrorCode.HookNotFound]:
    "That webhook was already removed from this gateway.",
  [NessaCloudHooksErrorCode.DeadLetterNotFound]:
    "That rejected delivery notice was already dismissed.",
  [NessaCloudHooksErrorCode.ConversationNotFound]:
    "The selected conversation could not be found.",
  [NessaCloudHooksErrorCode.ConversationForbidden]:
    "You do not have permission to deliver turns into that conversation.",
  [NessaCloudHooksErrorCode.NessaCloudQuotaExceeded]:
    "Your Nessa Cloud account has reached its webhook limit for this plan tier.",
  [NessaCloudHooksErrorCode.NessaCloudUpstreamUnavailable]:
    "Nessa Cloud webhook service could not be reached. Try again.",
  [NessaCloudHooksErrorCode.NessaCloudStorageUnavailable]:
    "Nessa could not save webhook state in your encrypted vault.",
  [NessaCloudHooksErrorCode.NessaCloudAuditUnavailable]:
    "Nessa could not record the webhook audit entry.",
}

export function webhookProviderLabel(provider: NessaCloudHookProvider): string {
  return Object.hasOwn(providerLabels, provider) ? providerLabels[provider] : "Webhook"
}

export function webhookStreamLabel(state: NessaCloudHooksStreamState): string {
  return Object.hasOwn(streamLabels, state) ? streamLabels[state] : "Idle"
}

export function deadLetterReasonText(reason: NessaCloudDeadLetterReason): string {
  return Object.hasOwn(deadLetterReasons, reason)
    ? deadLetterReasons[reason]
    : "Delivery could not be verified."
}

export function nessaCloudHooksErrorText(
  refusal: NessaCloudHooksErrorCode | undefined,
  fallback: string,
): string {
  if (refusal !== undefined && Object.hasOwn(refusals, refusal)) {
    return refusals[refusal]
  }
  return fallback
}

export function nessaCloudHooksProblem(
  cause: unknown,
  fallback: string,
): NessaCloudProblem {
  if (!(cause instanceof NessaCloudHooksError)) return { text: fallback }
  return { text: nessaCloudHooksErrorText(cause.refusal, fallback), runId: cause.runId }
}

export function formatQuotaSummary(quota: NessaCloudHooksQuotaResult): string {
  const tier = tierLabel(quota.tier)
  const ingest = `${quota.dailyIngestUsed.toLocaleString("en-US")} / ${quota.dailyIngestLimit.toLocaleString("en-US")} events today`
  const queued =
    quota.queuedEvents > 0
      ? ` · ${quota.queuedEvents.toLocaleString("en-US")} queued`
      : ""
  return `${tier} plan · ${ingest}${queued}`
}

export function sampleCurlCommand(
  url: string,
  secret: string,
  provider: NessaCloudHookProvider,
): string {
  if (provider === NessaCloudHookProvider.Custom) {
    return `BODY='{"title":"Deploy finished","summary":"v1.4.2 is live"}'
SIG=$(printf '%s' "$BODY" | openssl dgst -sha256 -hmac '${secret}' -hex | awk '{print $2}')
curl -X POST '${url}' \\
  -H 'Content-Type: application/json' \\
  -H "X-Nessa-Signature: sha256=$SIG" \\
  -d "$BODY"`
  }
  const preset =
    WEBHOOK_PROVIDER_PRESETS.find((item) => item.id === provider) ??
    WEBHOOK_PROVIDER_PRESETS[0]
  if (provider === NessaCloudHookProvider.GithubApp) {
    return `# Paste ${url} in Nessa Cloud → Integrations → GitHub
# Signed automatically by Nessa Cloud (${preset.signatureHeader})`
  }
  return `# Header required at ${url}:
# ${preset.signatureHeader} (HMAC-SHA256 using your signing secret)`
}

export interface NessaCloudWebhooksGateway {
  readonly list: () => Promise<NessaCloudHooksListResult>
  readonly create: (
    params: NessaCloudHookCreateParams,
  ) => Promise<NessaCloudHookCreateResult>
  readonly revoke: (hookId: string) => Promise<NessaCloudHooksListResult>
  readonly quota: () => Promise<NessaCloudHooksQuotaResult>
  readonly deadLetters: () => Promise<NessaCloudDeadLettersResult>
  readonly dismissDeadLetter: (id: string) => Promise<NessaCloudDeadLettersResult>
}

export function nessaCloudWebhooksGateway(
  connected: () => Promise<NessaCloudWebhooksClient>,
): NessaCloudWebhooksGateway {
  return {
    list: async () => requireWebhooks(await connected()).list(),
    create: async (params) => requireWebhooks(await connected()).create(params),
    revoke: async (hookId) => requireWebhooks(await connected()).revoke({ hookId }),
    quota: async () => requireWebhooks(await connected()).quota(),
    deadLetters: async () => requireWebhooks(await connected()).deadLetters(),
    dismissDeadLetter: async (id) =>
      requireWebhooks(await connected()).dismissDeadLetter({ id }),
  }
}
