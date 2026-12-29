import type { AgentsListResult } from "@nessa/client/internal"
import type { ModelCatalog } from "../../model/model-catalog"

export function modelCatalog(listing: AgentsListResult): ModelCatalog {
  return {
    gatewayEpoch: listing.gatewayEpoch,
    snapshotId: listing.snapshotId,
    agents: listing.items.map((option) => ({
      agent: option.agent,
      models: option.models.map((model) => ({
        modelId: model.modelId,
        displayName: model.displayName,
        reasoning: model.reasoning
          ? { effortLevels: model.effortLevels, startLevels: model.startLevels }
          : null,
        fastMode: model.fastMode,
        maxContextWindowTokens: model.maxContextWindowTokens,
        approvalModes: model.approvalModes.map((choice) => choice.id),
        ...(model.unlisted ? { unlisted: true as const } : {}),
        ...(model.modelId === option.defaultModel ? { agentDefault: true as const } : {}),
      })),
    })),
  }
}
