import { NessaRpcError, type GroupErrorCode, type PersonErrorCode } from "@nessa/client"
import type { TeamRefusal } from "../model/team-page"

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

export function listRefusalText(error: unknown): string {
  return error instanceof NessaRpcError && error.code === "forbidden"
    ? "Only an admin of this organization manages teams."
    : retry
}
