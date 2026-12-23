import type { CloudLimit, CloudRefusal } from "../../cloud/model/refusal"
import type { UnseenEnd } from "../application/sharing-press"
import type { PageChange } from "../model/page-change"

const limits: Readonly<Record<CloudLimit, string>> = {
  published_pages: "You’ve published as many pages as your plan allows.",
  publishes_today: "You’ve published as often as your plan allows today.",
  page_size: "It’s too big for your plan.",
  live_time: "Your plan’s live time is used up for this month.",
  copied_bytes: "Your plan has no room for more copies.",
  people_at_once: "It has as many people as your plan allows.",
  saved_versions: "It has as many versions as it can keep.",
  library: "Your Library is full.",
  artifact_storage: "Your artifacts have no more room.",
}

export const pageStopped =
  "Nessa stopped this page, so nobody can open it. A person at Nessa looked at it and decided this."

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
      return pageStopped
    case "locked":
      return "Unlock your Nessa vault first."
    case "account_key_missing":
      return "This computer doesn’t have your account key yet. Open it in Settings › Accounts first."
    case "not_your_account":
      return "Only the person who signed in to Nessa Cloud here can do this."
    case "not_allowed":
      return "You can’t do this here."
    case "gone":
      return "It isn’t there any more."
    case "place_gone":
      return "That folder or project isn’t there any more. Choose another place."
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
    case "access_changed":
      return "Who can open this was changed on another computer. Choose it again here first."
    case "chat_put_away":
      return "This app’s chat was archived or deleted, so its agent can’t merge."
    case "not_publishable":
      return "This can’t be published."
    case "unpublished_versions":
      return "You have changes here that aren’t published. Publish them or make a copy first."
    case "copies_off":
      return "The owner doesn’t let others copy this."
    case "shared_content_stays":
      return "This can’t be changed right now for an app with shared content."
    case "wrong_code":
      return "That isn’t the right code."
    case "recovery_code_needed":
      return "This takes your recovery code."
    case "recovery_code_missing":
      return "Save your recovery code first."
  }
}

const lostThings: Readonly<Record<PageChange["kind"], string>> = {
  publish: "publishing it",
  update: "the update",
  make_live: "the version change",
  make_public: "making it public",
  make_link_only: "making it link only",
  make_private: "making it private",
  renew_link: "the new link",
  set_options: "a changed rule",
  set_together: "a changed rule",
  let_servers_read: "a changed rule",
  take_down: "taking it down",
  delete: "deleting the page",
  go_back_to_content: "the earlier copy",
  invite: "an invite",
  set_role: "a changed role",
  remove_person: "removing someone",
  publish_draft: "the draft",
  close_draft: "closing the draft",
  merge: "the merge",
}

export function lostWords({ kind }: Pick<PageChange, "kind">): string {
  return `Nessa Cloud didn’t answer, so ${lostThings[kind]} may have gone through.`
}

const undone: Readonly<Record<PageChange["kind"], (name: string) => string>> = {
  publish: (name) => `publish ${name}`,
  update: (name) => `update ${name}`,
  make_live: (name) => `change the version of ${name}`,
  make_public: (name) => `make ${name} public`,
  make_link_only: (name) => `make ${name} link only`,
  make_private: (name) => `make ${name} private`,
  renew_link: (name) => `make a new link for ${name}`,
  set_options: (name) => `change a rule of ${name}`,
  set_together: (name) => `change a rule of ${name}`,
  let_servers_read: (name) => `change a rule of ${name}`,
  take_down: (name) => `take ${name} down`,
  delete: (name) => `delete ${name}’s page`,
  go_back_to_content: (name) => `go back to an earlier copy of ${name}`,
  invite: (name) => `invite someone to ${name}`,
  set_role: (name) => `change a role on ${name}`,
  remove_person: (name) => `remove someone from ${name}`,
  publish_draft: (name) => `publish a draft of ${name}`,
  close_draft: (name) => `close the draft of ${name}`,
  merge: (name) => `merge ${name}`,
}

export function unseenWords({ name = "the page", kind, refusal, isLost }: UnseenEnd): {
  readonly title: string
  readonly body: string
} {
  return isLost
    ? { title: `Look at ${name} again`, body: lostWords({ kind }) }
    : { title: `Couldn’t ${undone[kind](name)}`, body: refusalWords(refusal) }
}
