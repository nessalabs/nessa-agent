export type AccountLimit =
  | "stored_bytes"
  | "pages"
  | "live_bytes"
  | "people_at_once"
  | "publishes_per_day"
  | "page_opens_per_day"
  | "live_seconds_per_month"
  | "devices"
  | "webhook_addresses"

export type CloudLimit =
  | AccountLimit
  | "account"
  | "page_size"
  | "saved_versions"
  | "library"
  | "artifact_storage"

export interface LimitReached {
  readonly kind: "limit_reached"
  readonly limit: CloudLimit
  readonly most?: number
  readonly tierHelps?: boolean
  readonly whileNew?: boolean
  readonly resetsAt?: number
}

export type CloudRefusal =
  | { readonly kind: "not_available" }
  | { readonly kind: "offline" }
  | { readonly kind: "unanswered"; readonly runId?: string }
  | { readonly kind: "malformed"; readonly runId?: string }
  | { readonly kind: "unavailable"; readonly runId?: string }
  | { readonly kind: "signed_out" }
  | { readonly kind: "username_needed" }
  | { readonly kind: "paused"; readonly forEveryone?: boolean }
  | { readonly kind: "page_stopped" }
  | { readonly kind: "locked" }
  | { readonly kind: "account_key_missing" }
  | { readonly kind: "not_allowed" }
  | { readonly kind: "not_your_account" }
  | { readonly kind: "gone" }
  | { readonly kind: "place_gone" }
  | { readonly kind: "already_invited" }
  | LimitReached
  | { readonly kind: "address_taken" }
  | { readonly kind: "address_not_allowed" }
  | { readonly kind: "changed_since" }
  | { readonly kind: "access_changed" }
  | { readonly kind: "chat_put_away" }
  | { readonly kind: "not_publishable" }
  | { readonly kind: "unpublished_versions" }
  | { readonly kind: "copies_off" }
  | { readonly kind: "shared_content_stays" }
  | { readonly kind: "wrong_code" }
  | { readonly kind: "recovery_code_missing" }
  | { readonly kind: "recovery_code_needed" }

export type CloudRefusalKind = CloudRefusal["kind"]

export class CloudRefused extends Error {
  readonly refusal: CloudRefusal

  constructor(refusal: CloudRefusal) {
    super(`Nessa Cloud refused: ${refusal.kind}`)
    this.name = "CloudRefused"
    this.refusal = refusal
  }
}

export function refusalOf(error: unknown): CloudRefusal {
  return error instanceof CloudRefused ? error.refusal : { kind: "unanswered" }
}

const uncertain: Readonly<Record<CloudRefusalKind, boolean>> = {
  not_available: false,
  offline: false,
  unanswered: true,
  malformed: true,
  unavailable: true,
  signed_out: false,
  username_needed: false,
  paused: false,
  page_stopped: false,
  locked: false,
  account_key_missing: false,
  not_allowed: false,
  not_your_account: false,
  gone: false,
  place_gone: false,
  already_invited: false,
  limit_reached: false,
  address_taken: false,
  address_not_allowed: false,
  changed_since: false,
  access_changed: false,
  chat_put_away: false,
  not_publishable: false,
  unpublished_versions: false,
  copies_off: false,
  shared_content_stays: false,
  wrong_code: false,
  recovery_code_missing: false,
  recovery_code_needed: false,
}

export function mayHaveHappened(refusal: CloudRefusal): boolean {
  return uncertain[refusal.kind]
}

type Outage = Extract<CloudRefusal, { readonly runId?: string }>

function isOutage(refusal: CloudRefusal): refusal is Outage {
  return uncertain[refusal.kind]
}

export function inRun(refusal: CloudRefusal, runId: string | undefined): CloudRefusal {
  return runId !== undefined && isOutage(refusal) ? { ...refusal, runId } : refusal
}

export function runOf(refusal: CloudRefusal): string | undefined {
  return isOutage(refusal) ? refusal.runId : undefined
}
