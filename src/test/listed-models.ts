import { catalogModels } from "../desktop/model/model-catalog"
import { fixtureCatalog } from "../desktop/workspace/adapters/in-memory/fixture-catalog"

export const listedModels = () => catalogModels(fixtureCatalog)
