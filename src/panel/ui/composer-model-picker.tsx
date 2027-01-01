import * as React from "react"
import { ModelPicker, type ModelPickerGroup } from "@nessa-ui/react/model-picker"
import type { AgentsListResult } from "@nessa/client/internal"
import { pickerModels } from "../../agents/picker-models"
import { agentChoice } from "../../onboarding/model/onboarding"
import { AgentMark } from "../../onboarding/ui/agent-mark"

type ModelChoice = { agent: string; model: string }

function contextLabel(tokens: number) {
  return tokens >= 1_000_000
    ? `${Number((tokens / 1_000_000).toFixed(2))}M`
    : `${Math.round(tokens / 1_000)}K`
}

export function modelName(
  catalog: AgentsListResult,
  { agent, modelId }: { agent: string; modelId: string },
): string {
  const models = catalog.items.find((entry) => entry.agent === agent)?.models
  return models?.find((model) => model.modelId === modelId)?.displayName ?? modelId
}

export function agentMark(agent: string) {
  const known = agentChoice(agent)
  const name = known?.name ?? agent
  const mark = known ? (
    <AgentMark id={known.id} name={name} />
  ) : (
    <span aria-hidden="true" className="nessa-text-2 font-medium">
      {name.slice(0, 1).toUpperCase()}
    </span>
  )
  return { name, mark }
}

function groups(
  catalog: AgentsListResult,
  value: ModelChoice,
  valueName: string | undefined,
): ModelPickerGroup[] {
  const listed: ModelPickerGroup[] = catalog.items.map((entry) => {
    const { name, mark } = agentMark(entry.agent)
    return {
      id: entry.agent,
      label: entry.launchSource === "mock" ? `${name} mock` : name,
      icon: mark,
      models: pickerModels(
        entry.models,
        (model) => entry.agent === value.agent && model.modelId === value.model,
      ).map((model) => ({
        id: model.modelId,
        label: model.displayName,
        description: `${contextLabel(model.maxContextWindowTokens)} model max`,
        icon: mark,
      })),
    }
  })
  const group = listed.find((item) => item.id === value.agent)
  if (group?.models.some((model) => model.id === value.model)) return listed
  const { name, mark } = agentMark(value.agent)
  const unlisted = {
    id: value.model,
    label: valueName ?? value.model,
    description: "Not in this gateway's list",
    icon: mark,
  }
  return group
    ? listed.map((item) =>
        item === group ? { ...item, models: [...item.models, unlisted] } : item,
      )
    : [...listed, { id: value.agent, label: name, icon: mark, models: [unlisted] }]
}

export function ComposerModelPicker({
  catalog,
  value,
  valueName,
  onChoose,
}: {
  catalog: AgentsListResult
  value: ModelChoice
  valueName?: string
  onChoose: (choice: ModelChoice) => void
}) {
  const { agent, model } = value
  const choices = React.useMemo(
    () => groups(catalog, { agent, model }, valueName),
    [catalog, agent, model, valueName],
  )
  const current = choices
    .find((group) => group.id === value.agent)
    ?.models.find((model) => model.id === value.model)
  const name = current?.label ?? value.model
  const mocked =
    catalog.items.find((entry) => entry.agent === value.agent)?.launchSource === "mock"
  const [dismissed, setDismissed] = React.useState(false)
  const hovered = React.useRef(false)
  return (
    <span
      className="nessa-model-hint relative flex shrink-0"
      data-mock={mocked || undefined}
      data-dismissed={dismissed || undefined}
      onKeyDown={(event) => {
        if (event.key === "Escape") setDismissed(true)
      }}
      onPointerDown={() => setDismissed(true)}
      onPointerEnter={() => {
        hovered.current = true
        setDismissed(false)
      }}
      onPointerLeave={() => {
        hovered.current = false
        setDismissed(false)
      }}
      onBlur={() => {
        if (!hovered.current) setDismissed(false)
      }}
    >
      <ModelPicker
        groups={choices}
        value={{ providerId: value.agent, modelId: value.model }}
        onValueChange={(next) => {
          if (next.providerId === value.agent && next.modelId === value.model) return
          onChoose({ agent: next.providerId, model: next.modelId })
        }}
        side="top"
        align="end"
        triggerLabel={mocked ? `Model: ${name}, mock agent` : `Model: ${name}`}
        className="nessa-composer-control nessa-composer-model px-2.5 [&>span:nth-of-type(2)]:sr-only [&>svg:last-child]:hidden"
        contentClassName="nessa-composer-model-content"
      />
      <span aria-hidden="true" data-slot="model-hint" className="nessa-model-hint-label">
        {current?.icon ? (
          <span className="flex size-3.5 items-center justify-center [&_svg]:size-3.5">
            {current.icon}
          </span>
        ) : null}
        {mocked ? `${name} · Mock` : name}
      </span>
    </span>
  )
}
