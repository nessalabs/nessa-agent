import {
  agentChoice,
  agentForCatalogProvider,
  agentChoices,
  type AgentId,
} from "../../onboarding/model/onboarding"

export interface ComposerModel {
  provider: string
  modelId: string
  displayName: string
  reasoning: { effortLevels: readonly string[]; startLevels: readonly string[] } | null
  fastMode: boolean
  maxContextWindowTokens: number
  unlisted?: true
}

export interface ComposerProvider {
  id: string
  label: string
  models: ComposerModel[]
}

export function providerLabel(id: string): string {
  const agent = agentForCatalogProvider(id)
  return (
    (agent === undefined ? undefined : agentChoice(agent)?.description.modelMaker) ?? id
  )
}

export function agentForProvider(id: string): AgentId | undefined {
  return agentForCatalogProvider(id)
}

export function groupByProvider(models: readonly ComposerModel[]): ComposerProvider[] {
  const groups: ComposerProvider[] = []
  for (const model of models) {
    const group = groups.find((candidate) => candidate.id === model.provider)
    if (group) group.models.push(model)
    else
      groups.push({
        id: model.provider,
        label: providerLabel(model.provider),
        models: [model],
      })
  }
  return groups
}

export function pickerModels(
  models: readonly ComposerModel[],
  kept: { provider: string; modelId: string } | null | undefined,
): readonly ComposerModel[] {
  return models.filter(
    (model) =>
      model.unlisted === undefined ||
      (model.provider === kept?.provider && model.modelId === kept.modelId),
  )
}

export function composerModelById(
  models: readonly ComposerModel[],
  modelId: string,
): ComposerModel | undefined {
  return models.find((model) => model.modelId === modelId)
}

export function listedModel(
  models: readonly ComposerModel[],
  provider: string,
  modelId: string,
): ComposerModel | undefined {
  return models.find((model) => model.provider === provider && model.modelId === modelId)
}

export function defaultComposerModel(
  models: readonly ComposerModel[],
): ComposerModel | undefined {
  const offered = agentChoices().find((choice) => choice.offeredAtSetup)?.description
  return (
    models.find(
      (model) =>
        model.provider === offered?.catalogProvider &&
        model.modelId === offered.composerDefaultModel,
    ) ?? models[0]
  )
}

export interface ThinkingLevel {
  readonly value: string
  readonly label: string
  readonly description: string
  readonly utmost?: true
}

const levelWords: readonly { name: string; label: string; description: string }[] = [
  { name: "none", label: "None", description: "Answers without thinking" },
  { name: "low", label: "Low", description: "Quick answers" },
  { name: "medium", label: "Medium", description: "Balanced" },
  { name: "high", label: "High", description: "Works it through" },
  { name: "xhigh", label: "Extra high", description: "Stays with long, hard work" },
  { name: "max", label: "Max", description: "Thinks as long as it needs" },
]

export const defaultThinkingLevel = "medium"

export function startLevelsFor(
  model: ComposerModel | undefined,
): readonly ThinkingLevel[] {
  const starts = model?.reasoning?.startLevels ?? []
  return thinkingLevelsFor(model).filter(({ value }) => starts.includes(value))
}

export function thinkingLevelsFor(
  model: ComposerModel | undefined,
): readonly ThinkingLevel[] {
  const names = model?.reasoning?.effortLevels ?? []
  const max = names.indexOf("max")
  return names.map((name, index) => {
    const words = levelWords.find((entry) => entry.name === name)
    const utmost = max >= 0 && index > max
    return {
      value: name,
      label: words?.label ?? name.charAt(0).toUpperCase() + name.slice(1),
      description: words?.description ?? (utmost ? "Its deepest thinking, past Max" : ""),
      ...(utmost ? { utmost: true as const } : {}),
    }
  })
}

export function offeredLevelIndex(
  levels: readonly ThinkingLevel[],
  value: string,
): number {
  const exact = levels.findIndex((level) => level.value === value)
  if (exact >= 0) return exact
  const rank = levelRank(value)
  if (rank < 0) return 0
  let below = 0
  levels.forEach((level, index) => {
    const standing = levelRank(level.value)
    if (standing >= 0 && standing <= rank) below = index
  })
  return below
}

export function levelRank(value: string | undefined): number {
  return levelWords.findIndex((entry) => entry.name === value)
}

export function shortModelName(
  model: ComposerModel,
  models: readonly ComposerModel[],
): string {
  const [first, ...rest] = model.displayName.split(" ")
  const siblings = models.filter((other) => other.provider === model.provider)
  const shared =
    rest.length > 0 &&
    siblings.length > 1 &&
    siblings.every((other) => other.displayName.split(" ")[0] === first)
  return shared ? rest.join(" ") : model.displayName
}
