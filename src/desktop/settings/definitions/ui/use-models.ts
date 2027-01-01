import { useMemo } from "react"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import type { DefinitionRuns } from "../model/definition"
import { agentForProvider, type ComposerModel } from "../../../model/composer-options"
import { LOCAL_GATEWAY_ID, useActiveWorkspace } from "../../../workspace"
import { useWorkspaceSelector } from "../../../workspace/adapters/store/hooks"
import { gatewayModels } from "../../../workspace/application/workspace-state"

export function useModels(): readonly ComposerModel[] {
  const gateway = useActiveWorkspace()?.activeWorkspaceId ?? LOCAL_GATEWAY_ID
  const all = useWorkspaceSelector((state) => gatewayModels(state.workspace, gateway))
  return useMemo(
    () => all.filter(({ provider }) => agentForProvider(provider) !== undefined),
    [all],
  )
}

export function withTheirs(
  runs: DefinitionRuns | undefined,
  models: readonly ComposerModel[],
): readonly ComposerModel[] {
  if (!runs?.model || modelOf(runs, models)) return models
  const provider =
    (runs.agent && agentChoice(runs.agent)?.description.catalogProvider) ??
    runs.agent ??
    runs.model
  return [
    {
      provider,
      modelId: runs.model,
      displayName: runs.model,
      reasoning: null,
      fastMode: false,
      maxContextWindowTokens: 0,
    },
    ...models,
  ]
}

export function modelOf(
  runs: DefinitionRuns | undefined,
  models: readonly ComposerModel[],
): ComposerModel | undefined {
  if (!runs?.model) return undefined
  return models.find(
    ({ provider, modelId }) =>
      modelId === runs.model &&
      (runs.agent === undefined ||
        provider === runs.agent ||
        agentForProvider(provider) === runs.agent),
  )
}

export function useModelName(runs: DefinitionRuns | undefined): string | undefined {
  const models = useModels()
  return modelOf(runs, models)?.displayName ?? runs?.model
}
