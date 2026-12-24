import {
  NessaCloudDeadLetterReason,
  NessaCloudHookProvider,
  NessaCloudHooksError,
  NessaCloudHooksErrorCode,
  NessaCloudHooksStreamState,
  type NessaCloudDeadLetter,
  type NessaCloudDeadLettersResult,
  type NessaCloudHookCreateParams,
  type NessaCloudHookCreateResult,
  type NessaCloudHooksApi,
  type NessaCloudHooksListResult,
} from "@nessa/client/internal"
import nessaCloudDefaults from "../../../../protocol/defaults/nessa-cloud.json"
import type { NessaCloudProblem } from "./nessa-cloud-gateway"

export const NESSA_CLOUD_WEB_ORIGIN = nessaCloudDefaults.webUrl.replace(/\/+$/, "")

export function githubAppConnectUrl(hookUrl: string): string {
  return `${NESSA_CLOUD_WEB_ORIGIN}/integrations/github#hookUrl=${encodeURIComponent(hookUrl)}`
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
  readonly instructions: string
  readonly secretIsFrom?: string
}

export const WEBHOOK_PROVIDER_PRESETS: readonly WebhookProviderPreset[] = [
  {
    id: NessaCloudHookProvider.GithubApp,
    label: "GitHub App (Nessa Cloud)",
    instructions:
      "Paste this URL in Nessa Cloud → Integrations → GitHub. Nessa Cloud signs what it sends here.",
  },
  {
    id: NessaCloudHookProvider.Github,
    label: "GitHub",
    instructions:
      "In GitHub → Settings → Webhooks, paste the URL as Payload URL, choose application/json, and paste the secret.",
  },
  {
    id: NessaCloudHookProvider.Linear,
    label: "Linear",
    secretIsFrom: "Linear",
    instructions:
      "In Linear → Settings → API → Webhooks, add this URL. Then paste the signing secret that Linear shows.",
  },
  {
    id: NessaCloudHookProvider.Stripe,
    label: "Stripe",
    secretIsFrom: "Stripe",
    instructions:
      "In Stripe, add an event destination with this URL. Then paste the signing secret that Stripe shows.",
  },
  {
    id: NessaCloudHookProvider.Sentry,
    label: "Sentry",
    secretIsFrom: "Sentry",
    instructions:
      "In your Sentry integration, paste this URL as Webhook URL. Then paste its client secret here.",
  },
  {
    id: NessaCloudHookProvider.Custom,
    label: "Custom HTTP",
    instructions:
      "Send JSON with X-Nessa-Signature: sha256=<HMAC-SHA256 of the body, in hex>.",
  },
]

export function webhookPreset(provider: NessaCloudHookProvider): WebhookProviderPreset {
  return (
    WEBHOOK_PROVIDER_PRESETS.find((preset) => preset.id === provider) ??
    WEBHOOK_PROVIDER_PRESETS[0]
  )
}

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
  [NessaCloudHooksStreamState.Live]: "Listening for webhooks",
  [NessaCloudHooksStreamState.Reconnecting]: "Reconnecting…",
}

const deadLetterReasons: Record<NessaCloudDeadLetterReason, string> = {
  [NessaCloudDeadLetterReason.GivenUp]:
    "Nessa Cloud keeps webhooks for 14 days. Send them again from the service they came from.",
  [NessaCloudDeadLetterReason.UnknownHook]:
    "It came to an address that isn’t in this list.",
  [NessaCloudDeadLetterReason.CannotBeOpened]:
    "It arrived damaged, or it was meant for another computer.",
  [NessaCloudDeadLetterReason.Unreadable]: "It arrived damaged.",
  [NessaCloudDeadLetterReason.NoSigningSecret]:
    "It came before you gave this webhook its signing secret.",
  [NessaCloudDeadLetterReason.MissingSignature]: "It wasn’t signed.",
  [NessaCloudDeadLetterReason.DuplicateSignature]: "It was signed more than once.",
  [NessaCloudDeadLetterReason.InvalidSignature]:
    "Its signature doesn’t match this webhook’s signing secret.",
  [NessaCloudDeadLetterReason.StaleTimestamp]:
    "It was signed more than five minutes before it arrived.",
  [NessaCloudDeadLetterReason.BudgetExceeded]:
    "This webhook had already sent 10 messages in 15 minutes.",
  [NessaCloudDeadLetterReason.UnauthorizedCreator]:
    "The person who made this webhook no longer has access.",
  [NessaCloudDeadLetterReason.ConversationUnavailable]:
    "Its chat was deleted or can’t be written to.",
  [NessaCloudDeadLetterReason.TurnRefused]: "The chat didn’t take it.",
  [NessaCloudDeadLetterReason.TurnUnconfirmed]: mayHaveReached(undefined),
  [NessaCloudDeadLetterReason.EventIdReused]:
    "It has the id of an earlier webhook, with another message.",
}

const refusals: Record<NessaCloudHooksErrorCode, string> = {
  [NessaCloudHooksErrorCode.VaultLocked]: "Unlock Nessa to manage incoming webhooks.",
  [NessaCloudHooksErrorCode.NessaCloudNotConfigured]:
    "Nessa Cloud webhooks are not configured on this gateway.",
  [NessaCloudHooksErrorCode.NessaCloudNotConnected]:
    "Sign in to Nessa Cloud before creating webhooks.",
  [NessaCloudHooksErrorCode.HookLimitReached]:
    "You have as many webhooks as you can have. Remove one first.",
  [NessaCloudHooksErrorCode.HookNotFound]:
    "That webhook was already removed from this gateway.",
  [NessaCloudHooksErrorCode.DeadLetterNotFound]:
    "This list has changed since you opened it. This is the newest one.",
  [NessaCloudHooksErrorCode.ConversationNotFound]:
    "The selected chat could not be found.",
  [NessaCloudHooksErrorCode.ConversationForbidden]:
    "You do not have permission to deliver turns into that chat.",
  [NessaCloudHooksErrorCode.WebhooksPaused]:
    "Nessa Cloud isn’t making new webhooks right now. Try again later.",
  [NessaCloudHooksErrorCode.NessaCloudUpstreamUnavailable]:
    "Nessa Cloud could not be reached. Try again.",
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

function mayHaveReached(chat: string | undefined): string {
  return chat === undefined
    ? "It may have reached a chat. Look for it before you send it again."
    : `It may have reached ${chat}. Look there before you send it again.`
}

export function deadLetterDetail(entry: NessaCloudDeadLetter, chat?: string): string {
  const reason =
    entry.reason === NessaCloudDeadLetterReason.TurnUnconfirmed
      ? mayHaveReached(chat)
      : deadLetterReasonText(entry.reason)
  const isTheTitle = entry.reason === NessaCloudDeadLetterReason.GivenUp
  return entry.count === 1 || isTheTitle
    ? reason
    : `${reason} This happened to ${entry.count} webhooks.`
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
  const text =
    cause.code === "invalid_request"
      ? "Nessa couldn’t use that. Check what you typed and try again."
      : nessaCloudHooksErrorText(cause.refusal, fallback)
  return { text, runId: cause.runId }
}

export function deadLetterTitle(entry: NessaCloudDeadLetter): string {
  if (entry.reason === NessaCloudDeadLetterReason.GivenUp) {
    return entry.count === 1 ? "1 webhook missed" : `Up to ${entry.count} webhooks missed`
  }
  if (entry.hookLabel) return entry.hookLabel
  if (entry.provider) return webhookProviderLabel(entry.provider)
  const isAboutSeveral = entry.hookId === undefined && entry.count > 1
  return isAboutSeveral ? "Several addresses" : "Unknown address"
}

export function sampleCurlCommand(url: string, secret: string): string {
  return `BODY='{"title":"Deploy finished","summary":"v1.4.2 is live"}'
SIG=$(printf '%s' "$BODY" | openssl dgst -sha256 -hmac '${secret}' -hex | awk '{print $2}')
curl -X POST '${url}' \\
  -H 'Content-Type: application/json' \\
  -H "X-Nessa-Signature: sha256=$SIG" \\
  -d "$BODY"`
}

export interface NessaCloudWebhooksGateway {
  readonly list: () => Promise<NessaCloudHooksListResult>
  readonly create: (
    params: NessaCloudHookCreateParams,
  ) => Promise<NessaCloudHookCreateResult>
  readonly setSigningSecret: (
    hookId: string,
    signingSecret: string,
  ) => Promise<NessaCloudHooksListResult>
  readonly revoke: (hookId: string) => Promise<NessaCloudHooksListResult>
  readonly deadLetters: () => Promise<NessaCloudDeadLettersResult>
  readonly dismissDeadLetter: (id: string) => Promise<NessaCloudDeadLettersResult>
}

export function nessaCloudWebhooksGateway(
  connected: () => Promise<NessaCloudWebhooksClient>,
): NessaCloudWebhooksGateway {
  return {
    list: async () => requireWebhooks(await connected()).list(),
    create: async (params) => requireWebhooks(await connected()).create(params),
    setSigningSecret: async (hookId, signingSecret) =>
      requireWebhooks(await connected()).setSigningSecret({ hookId, signingSecret }),
    revoke: async (hookId) => requireWebhooks(await connected()).revoke({ hookId }),
    deadLetters: async () => requireWebhooks(await connected()).deadLetters(),
    dismissDeadLetter: async (id) =>
      requireWebhooks(await connected()).dismissDeadLetter({ id }),
  }
}
