import type { AccountKeyChange, CloudRefusal, HeldChange } from "../../cloud"

export function refusalText(refusal: CloudRefusal): string {
  switch (refusal.kind) {
    case "offline":
      return "You’re offline."
    case "signed_out":
      return "Your Nessa Cloud session expired. Sign in again."
    case "locked":
      return "Nessa is locked."
    case "wrong_code":
      return "That’s not your recovery code. Check it and try again."
    case "paused":
      return "Your Nessa Cloud account is paused."
    case "not_available":
      return "Nessa Cloud can’t do this yet."
    case "recovery_code_missing":
      return "Make a recovery code in Settings › Security first."
    case "unanswered":
    case "malformed":
    case "unavailable":
      return "Nessa Cloud didn’t answer."
    case "account_key_missing":
    case "username_needed":
    case "page_stopped":
    case "not_allowed":
    case "gone":
    case "already_invited":
    case "limit_reached":
    case "address_taken":
    case "address_not_allowed":
    case "changed_since":
    case "access_changed":
    case "chat_put_away":
    case "not_publishable":
    case "unpublished_versions":
    case "copies_off":
    case "shared_content_stays":
      return "Nessa Cloud didn’t allow that."
  }
}

export type Outcome =
  | { readonly kind: "none" }
  | { readonly kind: "busy" }
  | { readonly kind: "unread"; readonly refusal: CloudRefusal }
  | { readonly kind: "unsure"; readonly refusal: CloudRefusal }
  | { readonly kind: "refused"; readonly refusal: CloudRefusal }

export function outcomeOf(
  change: HeldChange<AccountKeyChange>,
  readRefusal: CloudRefusal | undefined,
): Outcome {
  switch (change.kind) {
    case "none":
      return { kind: "none" }
    case "sending":
      return { kind: "busy" }
    case "confirming":
      return readRefusal ? { kind: "unread", refusal: readRefusal } : { kind: "busy" }
    case "refused":
      return { kind: "refused", refusal: change.refusal }
    case "unsure":
      return {
        kind: ["wrong_code", "gone"].includes(change.refusal.kind) ? "refused" : "unsure",
        refusal: change.refusal,
      }
  }
}
