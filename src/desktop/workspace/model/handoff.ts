import { agentChoice } from "../../../onboarding/model/onboarding"
import type { ComposerModel } from "../../model/composer-options"
import type { Handoff, HandoffAgent } from "./transcript"

export function handoffLine(
  handoff: Handoff,
  models: readonly ComposerModel[],
): { label: string; meta?: string } {
  switch (handoff.kind) {
    case "fork":
      return {
        label: "Forked from another chat",
        ...(handoff.omittedTurns > 0
          ? {
              meta: `${handoff.omittedTurns} earlier ${handoff.omittedTurns === 1 ? "turn" : "turns"} not shown`,
            }
          : {}),
      }
    case "restart":
      return { label: "Started fresh", meta: modelLabel(handoff.to, models) }
    case "switch": {
      const { from, to } = handoff
      const model = modelLabel(to, models)
      if (!to.agent || from.agent === to.agent) return { label: `Switched to ${model}` }
      return {
        label: `Switched to ${agentChoice(to.agent)?.name ?? to.agent}`,
        meta: model,
      }
    }
  }
}

export function modelLabel(side: HandoffAgent, models: readonly ComposerModel[]): string {
  const provider = side.agent && agentChoice(side.agent)?.description.catalogProvider
  return (
    models.find(
      (entry) =>
        entry.modelId === side.model && (!provider || entry.provider === provider),
    )?.displayName ?? side.model
  )
}
