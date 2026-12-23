import type { AgentsListResult } from "@nessa/client/internal"
import type { ModelCatalog } from "../../model/model-catalog"

export function modelCatalog(listing: AgentsListResult): ModelCatalog {
  return {
    gatewayEpoch: listing.gatewayEpoch,
    snapshotId: listing.snapshotId,
    agents: listing.agents.map((option) => ({
      agent: option.agent,
      models: option.models.map((model) => ({
        modelId: model.modelId,
        displayName: model.displayName,
        reasoning: model.reasoning ? { effortLevels: model.effortLevels } : null,
        fastMode: model.fastMode,
        maxContextWindowTokens: model.maxContextWindowTokens,
      })),
    })),
  }
}
