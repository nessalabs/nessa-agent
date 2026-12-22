export type CloudLimit =
  | "published_pages"
  | "publishes_today"
  | "page_size"
  | "live_time"
  | "copied_bytes"
  | "people_at_once"

export type CloudRefusal =
  | { readonly kind: "not_available" }
  | { readonly kind: "offline" }
  | { readonly kind: "unanswered" }
  | { readonly kind: "malformed" }
  | { readonly kind: "unavailable" }
  | { readonly kind: "signed_out" }
  | { readonly kind: "username_needed" }
  | { readonly kind: "paused" }
  | { readonly kind: "page_stopped" }
  | { readonly kind: "locked" }
  | { readonly kind: "not_allowed" }
  | { readonly kind: "gone" }
  | { readonly kind: "already_invited" }
  | { readonly kind: "limit_reached"; readonly limit: CloudLimit; readonly most?: number }
  | { readonly kind: "address_taken" }
  | { readonly kind: "address_not_allowed" }
  | {
      readonly kind: "changed_since"
      readonly by?: string
      readonly what?: string
      readonly at?: number
    }
  | { readonly kind: "wrong_code" }
  | { readonly kind: "recovery_code_missing" }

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
  unavailable: false,
  signed_out: false,
  username_needed: false,
  paused: false,
  page_stopped: false,
  locked: false,
  not_allowed: false,
  gone: false,
  already_invited: false,
  limit_reached: false,
  address_taken: false,
  address_not_allowed: false,
  changed_since: false,
  wrong_code: false,
  recovery_code_missing: false,
}

export function mayHaveHappened(refusal: CloudRefusal): boolean {
  return uncertain[refusal.kind]
}
