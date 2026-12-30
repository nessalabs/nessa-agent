import { conversationErrorCode } from "../domain/conversation-error-code.js"
import { SessionErrorCode, type SessionAgentExit } from "../generated/product.js"
import { fitsProductShape } from "../protocol/product-shape.js"
import { refusalCode, refusalDetails } from "./refusal-code.js"

export const conversationCommandFailed = "Conversation command failed"
export const conversationControlUnanswered =
  "Conversation control did not return a trustworthy acknowledgement"

const REFUSALS: Partial<Record<SessionErrorCode, string>> = {
  not_supported: "This gateway does not offer that.",
  agent_not_configured:
    'This gateway is not set up for the agent this conversation asked for: its config.json names no runtime under that name. Add one under "agents.runtimes" and restart the gateway \u2014 from a Nessa checkout, `just server` writes one.',
  agent_unsupported:
    "This conversation runs on an agent this version of Nessa cannot open.",
  agent_unavailable:
    "This conversation's agent is not offered on this gateway right now: it is not enabled here, its launch changed since it was enabled, the catalog stopped listing it, or its program is not installed. Nothing was sent.",
  model_not_offered_by_provider:
    "The account this conversation runs on does not offer its model, so nothing was sent. Choose a model the picker offers, or another profile in a team's conversation.",
  context_not_restored:
    "The agent could not reopen this chat's saved session, so nothing was sent. Start fresh to carry the chat on in a new session that is given the earlier turns.",
  session_deleted:
    "This conversation was deleted. Its identity is never used again, so start a new conversation.",
  agent_startup_deadline:
    "The agent was still starting and ran out of time, so nothing was sent. Starting it is slowest the first time after an install or update, while the operating system scans the runtime. Retry normally succeeds once the runtime is warm.",
  sandbox_unavailable:
    "The gateway could not give this conversation's agent the sandbox it runs in, so the agent did not start and nothing was sent.",
  environment_not_configured:
    "This conversation was started on another computer by an older version of Nessa. Every computer now runs its own agents, so nothing was sent. Its history is still here; start a new conversation to carry on.",
  environment_unavailable:
    "The workspace this conversation runs in could not be opened, so nothing was sent. Retry once it is available.",
  not_a_repository:
    "This project's folder is not a Git repository, so the chat could not start from a branch. Nothing was made.",
  branch_not_found:
    "The project's repository has no branch with that name, or the branch lacks the project's folder, so no chat was made. List its branches and choose one of them.",
  folder_on_other_branch:
    "The project's folder is on another branch, so no chat was made. Switch it to that branch, or start the chat in its own copy.",
  own_copy_not_made:
    "The chat's own copy of the project could not be made, or an earlier one could not be cleared, so no chat was made. Check the disk's free space, then try again.",
  deferred_source_unavailable:
    "This conversation’s recorded version is no longer at its source. Other conversations are unchanged.",
  deferred_source_changed:
    "This conversation’s recorded version changed at its source, so it was not restored. Other conversations are unchanged.",
  revoked:
    "Access changed before the message was admitted, so nothing was saved. Sending it again needs a new message.",
  revoked_after_save:
    "The message was saved, then refused because its access changed before it reached the agent. Sending it again needs a new message.",
  unavailable_after_save:
    "The message was saved, then could not be checked because its access record could not be read. Sending it again needs a new message.",
  selection_changed: "The model changed in another window.",
  share_comment_only:
    "You can comment on this chat but not send to it. Ask the owner for use access.",
  rule_not_found: "That project rule or proposal could not be found.",
  revision_moved: "This changed since you last loaded it. Refresh and try again.",
  rule_basis_moved:
    "A cited project rule changed or was retired since this ask was prepared.",
  rule_limit_reached: "This project reached its rule or proposal limit.",
  rule_question_not_allowed:
    "A rule question cannot be opened right now for this project.",
}

export function conversationRefusalText(error: unknown): string | undefined {
  const sent = refusalCode(error)
  const code = sent === undefined ? undefined : conversationErrorCode(sent)
  if (code === undefined) return undefined
  return code === SessionErrorCode.AgentExited
    ? exitedText(refusalDetails(error))
    : REFUSALS[code]
}

function exitedText(details: unknown): string {
  const exit: SessionAgentExit = fitsProductShape(details, "SessionAgentExit")
    ? (details as SessionAgentExit)
    : {}
  const how =
    exit.code !== undefined
      ? ` (exit code ${exit.code})`
      : exit.signal !== undefined
        ? ` (signal ${exit.signal})`
        : ""
  return `Agent stopped at start${how}`
}
