import {
  NessaRpcError,
  type GroupErrorCode,
  type PersonErrorCode,
} from "@nessa/client/internal"
import type { InviteRefusal } from "../model/team-invites"
import type { TeamRefusal } from "../model/team-page"
import type { ProfileRefusal } from "../model/team-profiles"
import type { KeyRefusal } from "../model/model-keys"
import { providerName } from "./provider-names"

const retry = "That didn't go through. Try again."

const texts: Readonly<Record<GroupErrorCode | PersonErrorCode, string>> = {
  invalid_request: retry,
  revision_conflict: "Teams changed just now. Try again.",
  group_not_found: "That team isn't there any more.",
  group_parent_not_found: "That team isn't there any more.",
  group_root_fixed: "The top team stays where it is.",
  group_cycle: "A team can't go inside itself.",
  group_too_deep: "That would nest teams too deep.",
  group_has_children: "It still has teams inside it.",
  group_owns_resources: "It still owns work.",
  group_has_shares: "It’s still shared with people. Stop sharing it first.",
  group_member_not_found: "That person isn't in this team any more.",
  group_already_member: "They're already in this team.",
  group_not_member: "They aren't in this team.",
  group_capacity: "This organization has as many teams as it can hold.",
  group_store_unavailable: retry,
  person_not_found: "That person isn't in this organization any more.",
  person_capacity: "This organization can't take more renames.",
  person_store_unavailable: retry,
  membership_managed_by_provider: "People are managed at your identity provider.",
  invite_not_found: "That invite isn't waiting any more.",
  person_standing_conflict: "That person changed just now. Try again.",
  person_last_admin: "They’re the only admin. Make someone else an admin first.",
}

export function refusalText({ code, change }: TeamRefusal): string {
  if (
    code === "invalid_request" &&
    (change === "rename" || change === "create" || change === "name")
  )
    return "That name can't be used."
  if (code === "group_root_fixed" && (change === "add" || change === "remove"))
    return "Everyone in the organization is in the top team."
  return code !== undefined && Object.hasOwn(texts, code)
    ? texts[code as GroupErrorCode | PersonErrorCode]
    : retry
}

const inviteTexts: Readonly<Record<string, string>> = {
  forbidden: "Only an admin of this organization invites people.",
  person_capacity: "This organization can’t take more invites.",
  membership_managed_by_provider: texts.membership_managed_by_provider,
  invite_not_found: texts.invite_not_found,
}

export function inviteRefusalText({ code, change }: InviteRefusal): string {
  if (code === "invalid_request" && change === "invite")
    return "That email or name can’t be used."
  if (code === "person_standing_conflict")
    return change === "invite"
      ? "That email belongs to someone here or to someone who was removed."
      : "They have already signed in."
  return code !== undefined && Object.hasOwn(inviteTexts, code)
    ? (inviteTexts[code] ?? retry)
    : retry
}

export function listRefusalText(error: unknown): string {
  return error instanceof NessaRpcError && error.code === "forbidden"
    ? "Only an admin of this organization manages teams."
    : retry
}

const profileTexts: Readonly<Record<string, string>> = {
  revision_conflict: "Profiles changed just now. Try again.",
  profile_not_found: "That profile isn’t there any more.",
  profile_owner_not_found: "That team isn’t there any more.",
  profile_agent_unsupported: "Team chats can’t run that agent.",
  profile_model_unknown: "That model isn’t offered here.",
  profile_in_use: "Chats still use it.",
  profile_capacity: "This organization has as many profiles as it can hold.",
  profile_forbidden: "Only an admin manages this team’s profiles.",
}

export function profileRefusalText({ code, change }: ProfileRefusal): string {
  if (code === "invalid_request" && change === "save") return "That name can’t be used."
  return code !== undefined && Object.hasOwn(profileTexts, code)
    ? (profileTexts[code] ?? retry)
    : retry
}

export function keyRefusalText({ code, change, provider }: KeyRefusal): string {
  const name = providerName(provider)
  switch (code) {
    case "model_key_rejected":
      return `${name} didn’t accept that key.`
    case "model_provider_unanswered":
      return `${name} didn’t answer. Try again.`
    case "revision_conflict":
      return "Keys changed just now. Try again."
    case "group_not_found":
      return texts.group_not_found
    case "invalid_request":
      return change === "set" ? "That isn’t a key." : retry
    case "forbidden":
      return "Only an admin of this organization manages model keys."
    default:
      return retry
  }
}
