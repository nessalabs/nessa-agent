import type { AgentId } from "../../../onboarding/model/onboarding"
import {
  agentForProvider,
  defaultComposerModel,
  type ComposerModel,
} from "../../model/composer-options"
import type { StartLead } from "../application/ports"

export interface LeadChoice {
  readonly agent: AgentId
  readonly start: StartLead
}

export function leadChoices(models: readonly ComposerModel[]): LeadChoice[] {
  const first = defaultComposerModel(models)
  const ordered = first ? [first, ...models.filter((model) => model !== first)] : models
  const choices: LeadChoice[] = []
  for (const model of ordered) {
    const agent = agentForProvider(model.provider)
    if (!agent || choices.some((choice) => choice.agent === agent)) continue
    choices.push({ agent, start: { agent, model: model.modelId } })
  }
  return choices
}
