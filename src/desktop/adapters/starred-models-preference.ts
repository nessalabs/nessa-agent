import type { ModelRef } from "../workspace/model/workspace-index"
import { storedPreference } from "./stored-preference"

export const starredModelsLimit = 24

export function parseStarredModels(stored: unknown): readonly ModelRef[] {
  if (typeof stored !== "string") return []
  let entries: unknown
  try {
    entries = JSON.parse(stored)
  } catch {
    return []
  }
  if (!Array.isArray(entries)) return []
  const starred: ModelRef[] = []
  for (const entry of entries) {
    if (typeof entry !== "object" || entry === null) continue
    const { provider, modelId } = entry as Record<string, unknown>
    if (typeof provider !== "string" || typeof modelId !== "string") continue
    if (starred.some((each) => each.provider === provider && each.modelId === modelId))
      continue
    starred.push({ provider, modelId })
  }
  return starred.slice(-starredModelsLimit)
}

const starredModelsPreference = storedPreference<readonly ModelRef[]>({
  key: "nessa.desktop.starred-models",
  event: "nessa:desktop-starred-models",
  parse: parseStarredModels,
  serialize: (starred) =>
    JSON.stringify(
      starred
        .slice(-starredModelsLimit)
        .map(({ provider, modelId }) => ({ provider, modelId })),
    ),
})

export const useStarredModels = starredModelsPreference.usePreference
