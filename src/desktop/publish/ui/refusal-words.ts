import type { CloudLimit, CloudRefusal } from "../../cloud/model/refusal"

const limits: Readonly<Record<CloudLimit, string>> = {
  published_pages: "You’ve published as many pages as your plan allows.",
  publishes_today: "You’ve published as often as your plan allows today.",
  page_size: "It’s too big for your plan.",
  live_time: "Your plan’s live time is used up for this month.",
  copied_bytes: "Your plan has no room for more copies.",
  people_at_once: "It has as many people as your plan allows.",
  saved_versions: "It has as many versions as it can keep.",
  library: "Your Library is full.",
}

export function refusalWords(refusal: CloudRefusal): string {
  switch (refusal.kind) {
    case "offline":
      return "You’re offline. Try again when you’re back."
    case "unanswered":
    case "malformed":
    case "unavailable":
      return "Nessa Cloud didn’t answer, so this may have gone through."
    case "not_available":
      return "This isn’t available yet."
    case "signed_out":
      return "Sign in to Nessa Cloud first."
    case "username_needed":
      return "Pick a username for Nessa Cloud first."
    case "paused":
      return "Publishing is paused for your account."
    case "page_stopped":
      return "This page was stopped by Nessa."
    case "locked":
      return "Unlock your Nessa vault first."
    case "not_allowed":
      return "You can’t do this here."
    case "gone":
      return "It isn’t there any more."
    case "already_invited":
      return "They’re already on this page. Change what they can do under People."
    case "limit_reached":
      return limits[refusal.limit]
    case "address_taken":
      return "Someone has this address."
    case "address_not_allowed":
      return "This address can’t be used."
    case "changed_since":
      return "This changed a moment ago. Look at it and try again."
    case "not_publishable":
      return "This can’t be published."
    case "unpublished_versions":
      return "You have changes here that aren’t published. Publish them or make a copy first."
    case "copies_off":
      return "The owner doesn’t let others copy this."
    case "shared_content_stays":
      return "Changing this isn’t available yet for apps with shared content."
    case "wrong_code":
      return "That isn’t the right code."
    case "recovery_code_missing":
      return "Save your recovery code first."
  }
}
