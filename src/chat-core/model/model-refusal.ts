export const MODEL_UNCONFIRMED =
  "The model change isn’t confirmed. Sending checks it first."

export function modelRefusalText(code: string | undefined, agentName: string): string {
  switch (code) {
    case "agent_sign_in_required":
      return `${agentName} isn’t signed in where this chat runs. Sign it in there, then choose it again.`
    case "model_unavailable":
      return "This model isn’t available. Choose another model."
    case "model_not_offered_by_provider":
      return `${agentName}’s account doesn’t offer this model. Choose another model.`
    case "approval_mode_unavailable":
      return "This model doesn’t support the chat’s access. Choose another model."
    case "agent_unsupported":
    case "agent_unavailable":
      return "This agent isn’t available here. Choose another model."
    case "model_change_not_applied":
      return "Model didn’t change. Choose again to try."
    default:
      return "The model change wasn’t made. Choose again to try."
  }
}
