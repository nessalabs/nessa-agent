import type { PersonClient } from "../../src/index.ts"

export interface ListedModel {
  readonly agent: string
  readonly modelId: string
  readonly displayName: string
}

export async function listedModels(
  client: PersonClient,
): Promise<readonly ListedModel[]> {
  const { items: agents } = await client.agents.list()
  return agents.flatMap((entry) =>
    entry.models.map((model) => ({
      agent: entry.agent,
      modelId: model.modelId,
      displayName: model.displayName,
    })),
  )
}

export function otherModel(
  models: readonly ListedModel[],
  current: ListedModel | undefined,
): ListedModel | undefined {
  return (
    current &&
    models.find(
      (model) => model.agent === current.agent && model.modelId !== current.modelId,
    )
  )
}
