import type { AgentId } from "../../../onboarding/model/onboarding"
import { agentForProvider, type ComposerModel } from "../../model/composer-options"
import type { AgentStart, ModelRef } from "../../workspace/model/workspace-index"
import type { StartLead } from "../application/ports"

export interface LeadChoice {
  readonly agent: AgentId
  readonly start: StartLead
}

export function leadChoices(
  models: readonly ComposerModel[],
  startsOn: ModelRef | undefined,
  agents: readonly AgentStart[] | undefined,
): LeadChoice[] {
  if (agents) return choicesRun(agents, startsOn)
  const first = startsOn
    ? models.find(
        (model) =>
          model.provider === startsOn.provider && model.modelId === startsOn.modelId,
      )
    : undefined
  const ordered = first ? [first, ...models.filter((model) => model !== first)] : models
  const choices: LeadChoice[] = []
  for (const model of ordered) {
    const agent = agentForProvider(model.provider)
    if (!agent || choices.some((choice) => choice.agent === agent)) continue
    choices.push({ agent, start: { agent, model: model.modelId } })
  }
  return choices
}

function choicesRun(
  agents: readonly AgentStart[],
  startsOn: ModelRef | undefined,
): LeadChoice[] {
  const startingAgent = startsOn && agentForProvider(startsOn.provider)
  const choices = agents.flatMap((run): LeadChoice[] => {
    const agent = agentForProvider(run.model.provider)
    if (!agent || agent !== run.agent) return []
    const model =
      agent === startingAgent && startsOn ? startsOn.modelId : run.model.modelId
    return [{ agent, start: { agent, model } }]
  })
  const first = choices.find((choice) => choice.agent === startingAgent)
  return first ? [first, ...choices.filter((choice) => choice !== first)] : choices
}

export const nobody = ""

export function choiceOrDefault(
  choices: readonly LeadChoice[],
  picked: string | null,
): string {
  if (picked === nobody) return nobody
  return (
    choices.find((choice) => choice.agent === picked)?.agent ??
    choices[0]?.agent ??
    nobody
  )
}
