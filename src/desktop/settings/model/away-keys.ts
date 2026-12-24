export interface AwayKeyStanding {
  readonly agent: string
  readonly saved: boolean
}

export type AwayKeyRefusal =
  | "away_key_not_taken"
  | "away_key_storage_unavailable"
  | "away_key_audit_unavailable"
  | "vault_locked"
  | "invalid_request"
  | "not_allowed"
  | "not_signed_in"
  | "busy"
  | "unanswered"

export type AwayKeysTold =
  | { readonly ok: true; readonly keys: readonly AwayKeyStanding[] }
  | { readonly ok: false; readonly refusal: AwayKeyRefusal }

const words: Record<AwayKeyRefusal, string> = {
  away_key_not_taken: "This agent can’t sign in with a key.",
  away_key_storage_unavailable: "Couldn’t read or change the saved key. Try again.",
  away_key_audit_unavailable:
    "Couldn’t keep a record of this. Check whether the key changed, then try again.",
  vault_locked: "Nessa is locked. Unlock it, then try again.",
  invalid_request: "That doesn’t look like a whole API key. Copy it again.",
  not_allowed: "This window isn’t allowed to change keys.",
  not_signed_in: "This window isn’t allowed to change keys.",
  busy: "The gateway is busy. Try again.",
  unanswered: "The gateway didn’t answer. Try again.",
}

export function awayKeyWords(refusal: AwayKeyRefusal): string {
  return words[refusal]
}
