import type { AgentsListResult } from "@nessa/client"
import listed from "../../../../../protocol/defaults/agents-listed-fixture.json"
import type { ModelCatalog } from "../../../model/model-catalog"
import { modelCatalog } from "../listed-catalog"

export const fixtureListing = listed as AgentsListResult

export const fixtureCatalog: ModelCatalog = modelCatalog(fixtureListing)
