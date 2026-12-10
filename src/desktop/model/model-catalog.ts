import { agentChoices, type AgentChoice } from "../../onboarding/model/onboarding"
import type { ComposerModel } from "./composer-options"

export interface CatalogModel {
  readonly modelId: string
  readonly displayName: string
  readonly reasoning: { readonly effortLevels: readonly string[] } | null
  readonly fastMode: boolean
  readonly maxContextWindowTokens: number
}

export interface CatalogAgent {
  readonly agent: string
  readonly models: readonly CatalogModel[]
}

export interface ModelCatalog {
  readonly gatewayEpoch: string
  readonly snapshotId: number
  readonly agents: readonly CatalogAgent[]
}

type Stamp = Pick<ModelCatalog, "gatewayEpoch" | "snapshotId">

export function supersedes(held: Stamp | undefined, next: Stamp): boolean {
  return (
    held === undefined ||
    next.gatewayEpoch !== held.gatewayEpoch ||
    next.snapshotId >= held.snapshotId
  )
}

const noModels: readonly ComposerModel[] = Object.freeze([])
const made = new WeakMap<
  ModelCatalog,
  {
    readonly described: readonly AgentChoice[]
    readonly models: readonly ComposerModel[]
  }
>()

export function catalogModels(
  catalog: ModelCatalog | undefined,
  described: readonly AgentChoice[] = agentChoices(),
): readonly ComposerModel[] {
  if (catalog === undefined) return noModels
  const kept = made.get(catalog)
  if (kept?.described === described) return kept.models
  const models = Object.freeze(
    catalog.agents.flatMap((entry) => {
      const provider = described.find((choice) => choice.id === entry.agent)?.description
        .catalogProvider
      return provider === undefined
        ? []
        : entry.models.map((model) => Object.freeze({ provider, ...model }))
    }),
  )
  made.set(catalog, { described, models })
  return models
}
