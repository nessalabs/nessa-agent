import { orgLinkRefusal, orgRefusal } from "@nessa/client/internal"

const retry = "That didn't go through. Try again."

export function linkRefusalText(error: unknown): string {
  const link = orgLinkRefusal(error)
  if (link === "organization_mismatch")
    return "This Mac is linked to another team. Unlink it there first."
  if (link === "person_mismatch")
    return "Someone else linked this Mac. Only they can link it again."
  if (link === "statement_expired" || link === "statement_not_yet_valid")
    return "This Mac's clock and the team's disagree. Check the time and try again."
  if (link !== undefined && link.startsWith("statement_"))
    return "The team's answer didn't check out on this Mac. Try again."
  const org = orgRefusal(error)
  if (org === "not_a_member") return "You're no longer in this team."
  if (org === "gateway_proof_invalid")
    return "The team didn't accept this Mac's proof. Try again."
  return retry
}
