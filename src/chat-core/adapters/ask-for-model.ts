import type { WindowClient } from "@nessa/client/internal"
import type { ModelReceipt, ModelRequest } from "../model/model-change"

export const MODEL_NOT_CHANGED = "model_change_not_applied"

export class ModelNotChangedError extends Error {
  constructor(
    readonly uncertain: boolean,
    readonly code?: typeof MODEL_NOT_CHANGED,
  ) {
    super(code ?? "The gateway’s answer did not say whether the model changed.")
    this.name = "ModelNotChangedError"
  }
}

export async function askForModel(
  chat: Pick<WindowClient["chat"], "setModel" | "setAgent">,
  sessionId: string,
  { selection, attempt: { requestId, method } }: ModelRequest,
): Promise<ModelReceipt> {
  const params = { sessionId, agent: selection.agent, model: selection.modelId }
  if (method === "setModel") return chat.setModel(params, { requestId })
  const switched = await chat.setAgent(params, { requestId })
  if (switched.requestId !== requestId) throw new ModelNotChangedError(true)
  if (!switched.applied) throw new ModelNotChangedError(false, MODEL_NOT_CHANGED)
  if (!switched.approvalMode) throw new ModelNotChangedError(true)
  return {
    requestId,
    model: selection.modelId,
    approvalMode: switched.approvalMode,
    effect: "nextTurn",
  }
}
