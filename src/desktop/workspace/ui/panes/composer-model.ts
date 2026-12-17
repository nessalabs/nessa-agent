import type { ComposerNote } from "../../../ui/composer"
import type { ModelChoice, ModelControl } from "../../model/model-choice"
import { agentName } from "../../model/workspace-index"
import { composerModelById, type ComposerModel } from "../../../model/composer-options"

/**
 * What the model picker says of the session's model, in its tooltip: why
 * the last pick was not made, when a made one takes effect, or that a change
 * the source left unconfirmed is settled by the next send, which may then run
 * on the model it asked for rather than the one shown. A change on its way
 * says nothing: the picker already shows it, and Send waits for it
 * (`modelChanging`).
 */
export function modelPickerNote(
  choice: ModelChoice | undefined,
  control: ModelControl | undefined,
  busy: boolean,
  models: readonly ComposerModel[],
): ComposerNote | undefined {
  if (
    choice &&
    (choice.state === "refused" || choice.state === "unknown") &&
    choice.code === "conversation_configuration_changed"
  )
    return { tone: "warning", text: "This chat can’t be reopened." }
  if (busy) return undefined
  if (choice?.state === "superseded")
    return { tone: "warning", text: "The model changed in another window." }
  if (choice?.state === "unknown" && choice.code !== "turn_running")
    return {
      tone: "warning",
      text: "The model change isn’t confirmed. Sending checks it first.",
    }
  if (choice?.state === "refused")
    return { tone: "warning", text: refusalNote(choice.code, choice.selection.agent) }
  if (control?.pending?.status === "recovery_required") {
    const asked = composerModelById(models, control.pending.requestedModel)
    return {
      tone: "warning",
      text: `The change to ${asked?.displayName ?? control.pending.requestedModel} isn’t confirmed. Sending checks it first.`,
    }
  }
  if (control?.pending) return undefined
  if (choice) return undefined
  if (control?.effect === "nextTurn")
    return { tone: "neutral", text: "Model and thinking. Applies to the next turn." }
  if (control?.effect === "subsequentResponses")
    return {
      tone: "neutral",
      text: "Model and thinking. Applies to subsequent responses.",
    }
  return undefined
}

function refusalNote(code: string | undefined, agent: string): string {
  switch (code) {
    case "agent_sign_in_required":
      return `${agentName(agent)} isn’t signed in where this chat runs. Sign it in there, then choose it again.`
    case "model_unavailable":
      return "This model isn’t available. Choose another model."
    case "model_not_offered_by_provider":
      return `${agentName(agent)}’s account doesn’t offer this model. Choose another model.`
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
