import type { AgentsListDetailsResult, AgentsListResult } from "@nessa/client/internal"
import described from "../../../../../protocol/defaults/agents-described.json"
import listed from "../../../../../protocol/defaults/agents-listed-fixture.json"
import { learnAgents } from "../../../../onboarding/model/onboarding"
import type { ModelCatalog } from "../../../model/model-catalog"
import { modelCatalog } from "../listed-catalog"

export const fixtureListing = listed as AgentsListResult

export const fixtureCatalog: ModelCatalog = modelCatalog(fixtureListing)

export function learnFixtureAgents(): void {
  learnAgents(described as AgentsListDetailsResult)
}
