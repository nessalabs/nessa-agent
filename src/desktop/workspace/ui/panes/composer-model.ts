import { MODEL_UNCONFIRMED, modelRefusalText } from "../../../../chat-core"
import type { ComposerNote } from "../../../ui/composer"
import type { ModelChoice, ModelControl } from "../../model/model-choice"
import { agentName } from "../../model/workspace-index"
import { composerModelById, type ComposerModel } from "../../../model/composer-options"

export function modelPickerNote(
  choice: ModelChoice | undefined,
  control: ModelControl | undefined,
  busy: boolean,
  models: readonly ComposerModel[],
): ComposerNote | undefined {
  if (
    choice &&
    (choice.state === "refused" || choice.state === "unknown") &&
    choice.code === "session_setup_changed"
  )
    return { tone: "warning", text: "This chat can’t be reopened." }
  if (busy) return undefined
  if (choice?.state === "superseded")
    return { tone: "warning", text: "The model changed in another window." }
  if (choice?.state === "unknown" && choice.code !== "turn_running")
    return {
      tone: "warning",
      text: MODEL_UNCONFIRMED,
    }
  if (choice?.state === "refused")
    return {
      tone: "warning",
      text: modelRefusalText(choice.code, agentName(choice.selection.agent)),
    }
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
