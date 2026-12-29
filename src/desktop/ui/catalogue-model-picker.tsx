import type { RefObject } from "react"
import type { AgentId } from "../../onboarding/model/onboarding"
import {
  ModelLevelPicker,
  type ModelLevelPickerGroup,
} from "@nessa-ui/react/model-level-picker"
import { AgentMark, agentMarkDrawing } from "../../onboarding/ui/agent-mark"
import { useDescribedAgents } from "../../onboarding/ui/use-described-agents"
import { useStarredModels } from "../adapters/starred-models-preference"
import { pickerModels } from "../../agents/picker-models"
import {
  agentForProvider,
  defaultThinkingLevel,
  groupByProvider,
  listedModel,
  offeredLevelIndex,
  shortModelName,
  startLevelsFor,
  thinkingLevelsFor,
  type ComposerModel,
} from "../model/composer-options"
import type { ModelRef } from "../workspace/model/workspace-index"
import { useMockedAgents } from "../settings"

function ProviderMark({ id, label }: { id: string; label: string }) {
  const agent = agentForProvider(id)
  return (
    <span className="desktop-provider-mark">
      {agent ? (
        <AgentMark id={agent} name={label} />
      ) : (
        label.replace(/[^A-Z]/g, "").slice(0, 2) || label.charAt(0).toUpperCase()
      )}
    </span>
  )
}

const sameModel =
  (chosen: { provider: string; modelId: string } | null | undefined) =>
  (model: ComposerModel) =>
    model.provider === chosen?.provider && model.modelId === chosen.modelId

export function ModelMark({
  provider,
  models,
}: {
  provider: string
  models: readonly ComposerModel[]
}) {
  const known = groupByProvider(models).find((each) => each.id === provider)
  return known ? <ProviderMark id={known.id} label={known.label} /> : null
}

function ProviderGlyph({ id, label }: { id: string; label: string }) {
  const agent = agentForProvider(id)
  const drawing = agent ? agentMarkDrawing(agent) : undefined
  if (!drawing)
    return (
      <>{label.replace(/[^A-Z]/g, "").slice(0, 2) || label.charAt(0).toUpperCase()}</>
    )
  return (
    <svg aria-hidden="true" viewBox="0 0 24 24" fillRule="evenodd">
      <path d={drawing.path} fill="currentColor" />
    </svg>
  )
}

function levelPickerGroups(
  models: readonly ComposerModel[],
  mocked: ReadonlySet<string>,
  levelsOf = thinkingLevelsFor,
): ModelLevelPickerGroup[] {
  return groupByProvider(models).map((provider) => {
    const agent = agentForProvider(provider.id)
    const fill = agent ? agentMarkDrawing(agent)?.fill : undefined
    const branded = fill !== undefined && fill !== "currentColor"
    const mock = agent !== undefined && mocked.has(agent)
    return {
      id: provider.id,
      label: mock ? `${provider.label} mock` : provider.label,
      icon: <ProviderGlyph id={provider.id} label={provider.label} />,
      ...(branded ? { accent: fill } : {}),
      models: provider.models.map((model) => ({
        id: model.modelId,
        label: model.displayName,
        shortLabel: mock
          ? `Mock ${shortModelName(model, models)}`
          : shortModelName(model, models),
        levels: levelsOf(model).map((level) => ({
          value: level.value,
          label: level.label,
        })),
      })),
    }
  })
}

export function ComposerModelPicker({
  models,
  value,
  onModelChange,
  thinking,
  onThinkingChange,
  fast,
  disabled,
  className,
  alignTo,
  side,
  align,
}: {
  models: readonly ComposerModel[]
  value: ModelRef | null | undefined
  onModelChange?: (model: ModelRef) => void
  thinking: string
  onThinkingChange: (level: string) => void
  fast: { pressed: boolean; onPressedChange: (pressed: boolean) => void }
  disabled?: boolean
  className: string
  alignTo?: RefObject<HTMLElement | null>
  side: "top" | "bottom"
  align: "start" | "end"
}) {
  const [starred, setStarred] = useStarredModels()
  useDescribedAgents()
  const levelGroups = levelPickerGroups(
    pickerModels(models, sameModel(value)),
    useMockedAgents(),
  )
  const current = value ? listedModel(models, value.provider, value.modelId) : undefined
  const levelShownFor = (model: ComposerModel | undefined) => {
    const levels = thinkingLevelsFor(model)
    return levels[offeredLevelIndex(levels, thinking)]?.value
  }
  const shownLevel = levelShownFor(current)
  const groups = onModelChange
    ? levelGroups
    : levelGroups.map((group) => ({
        ...group,
        models: group.models.map((model) =>
          group.id === value?.provider && model.id === value.modelId
            ? model
            : { ...model, disabled: true },
        ),
      }))
  return (
    <ModelLevelPicker
      disabled={disabled}
      groups={groups}
      value={value ? { providerId: value.provider, modelId: value.modelId } : undefined}
      levelFor={(model, group) => levelShownFor(listedModel(models, group.id, model.id))}
      onValueChange={({ providerId, modelId, level }) => {
        const next = listedModel(models, providerId, modelId)
        if (!next) return
        const same = next.provider === value?.provider && next.modelId === value?.modelId
        if (!same && !onModelChange) return
        const levelAlone = same && level !== undefined && level !== shownLevel
        if (!levelAlone)
          onModelChange?.({ provider: next.provider, modelId: next.modelId })
        if (level !== undefined) onThinkingChange(level)
      }}
      starred={starred.map(({ provider, modelId }) => ({
        providerId: provider,
        modelId,
      }))}
      onStarredChange={(next) =>
        setStarred(
          next.map(({ providerId, modelId }) => ({ provider: providerId, modelId })),
        )
      }
      fast={{
        available: current?.fastMode === true,
        pressed: fast.pressed,
        onPressedChange: fast.onPressedChange,
      }}
      placeholder="Choose model"
      className={className}
      contentClassName="desktop-popover"
      alignTo={alignTo}
      side={side}
      align={align}
    />
  )
}

function catalogueGroups(
  models: readonly ComposerModel[],
  mocked: ReadonlySet<string>,
  levelled: boolean,
): ModelLevelPickerGroup[] {
  const groups = levelPickerGroups(models, mocked, startLevelsFor)
  if (levelled) return groups
  return groups.map((group) => ({
    ...group,
    models: group.models.map(({ levels: _levels, ...model }) => model),
  }))
}

export function CatalogueModelPicker({
  models,
  value,
  onChange,
  disabled,
  agents,
  level,
  className,
  open,
  onOpenChange,
}: {
  models: readonly ComposerModel[]
  value: ModelRef | null | undefined
  onChange?: (model: ModelRef, level?: string) => void
  disabled?: boolean
  agents?: readonly AgentId[]
  level?: string | null
  className: string
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  const [starred, setStarred] = useStarredModels()
  useDescribedAgents()
  const levelled = level !== undefined
  const all = catalogueGroups(
    pickerModels(models, sameModel(value)),
    useMockedAgents(),
    levelled,
  )
  const groups = agents
    ? all.filter((group) => {
        const agent = agentForProvider(group.id)
        return agent !== undefined && agents.includes(agent)
      })
    : all
  const levelFor = (providerId: string, modelId: string) => {
    if (!levelled) return undefined
    if (level === null && value?.provider === providerId && value.modelId === modelId)
      return undefined
    const levels = startLevelsFor(listedModel(models, providerId, modelId))
    return levels[offeredLevelIndex(levels, level ?? defaultThinkingLevel)]?.value
  }
  return (
    <ModelLevelPicker
      disabled={disabled || !onChange}
      open={open}
      onOpenChange={onOpenChange}
      groups={groups}
      value={value ? { providerId: value.provider, modelId: value.modelId } : undefined}
      levelFor={(model, group) => levelFor(group.id, model.id)}
      onValueChange={(chosen) => {
        const next = listedModel(models, chosen.providerId, chosen.modelId)
        if (!next) return
        onChange?.(
          { provider: next.provider, modelId: next.modelId },
          chosen.level ?? levelFor(next.provider, next.modelId),
        )
      }}
      starred={starred.map(({ provider, modelId }) => ({
        providerId: provider,
        modelId,
      }))}
      onStarredChange={(next) =>
        setStarred(
          next.map(({ providerId, modelId }) => ({ provider: providerId, modelId })),
        )
      }
      placeholder="Choose model"
      className={`desktop-catalogue-model ${className}`}
      contentClassName="desktop-popover"
    />
  )
}
