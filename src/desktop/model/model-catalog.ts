import { agentChoices, type AgentChoice } from "../../onboarding/model/onboarding"
import type { AccessMode } from "../workspace/model/access"
import type { ComposerModel } from "./composer-options"

export interface CatalogModel {
  readonly modelId: string
  readonly displayName: string
  readonly reasoning: {
    readonly effortLevels: readonly string[]
    readonly startLevels: readonly string[]
  } | null
  readonly fastMode: boolean
  readonly maxContextWindowTokens: number
  readonly approvalModes?: readonly AccessMode[]
  readonly unlisted?: true
  readonly agentDefault?: true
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
): readonly ComposerModel[] {
  if (catalog === undefined) return noModels
  const described = agentChoices()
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
