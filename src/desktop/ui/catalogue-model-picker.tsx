import type { AgentId } from "../../onboarding/model/onboarding"
import {
  ModelLevelPicker,
  type ModelLevelPickerGroup,
} from "@nessa-ui/react/model-level-picker"
import { AgentMark, agentMarkDrawing } from "../../onboarding/ui/agent-mark"
import { useDescribedAgents } from "../../onboarding/ui/use-described-agents"
import { useStarredModels } from "../adapters/starred-models-preference"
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

/**
 * A provider's mark on a small glass tile, like an app icon: the agent's own
 * mark from onboarding where nessa runs one for that provider, and the
 * capitals of its name otherwise.
 */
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

/**
 * A provider's mark drawn in `currentColor`, so the picker can colour it: in
 * the provider's own colour on a plain tile, and against it on the chosen
 * model's filled one. A provider with no shipped mark gets its capitals.
 */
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
      ...(branded ? { accent: fill, accentForeground: "#fff" } : {}),
      models: provider.models.map((model) => ({
        id: model.modelId,
        label: model.displayName,
        shortLabel: mock
          ? `Mock ${shortModelName(model, models)}`
          : shortModelName(model, models),
        levels: levelsOf(model).map((level) => ({
          value: level.value,
          label: level.label,
          ...(level.value === "none" ? { unlit: true } : {}),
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
  open,
  onOpenChange,
}: {
  models: readonly ComposerModel[]
  value: ModelRef | null | undefined
  onModelChange?: (model: ModelRef) => void
  thinking: string
  onThinkingChange: (level: string) => void
  fast: { pressed: boolean; onPressedChange: (pressed: boolean) => void }
  disabled?: boolean
  className: string
  /** Held outside where something other than its chip opens it, such as the composer's + menu. */
  open?: boolean
  onOpenChange?: (open: boolean) => void
}) {
  const [starred, setStarred] = useStarredModels()
  useDescribedAgents()
  const levelGroups = levelPickerGroups(models, useMockedAgents())
  const current = value ? listedModel(models, value.provider, value.modelId) : undefined
  // Where the model cannot change, the others are listed but cannot be chosen;
  // the model in use still takes another level.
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
      open={open}
      onOpenChange={onOpenChange}
      // A sideways trackpad swipe over a model's row moves its thinking level.
      swipeLevels
      groups={groups}
      value={value ? { providerId: value.provider, modelId: value.modelId } : undefined}
      levelFor={(model, group) => {
        const levels = thinkingLevelsFor(listedModel(models, group.id, model.id))
        return levels.length
          ? levels[offeredLevelIndex(levels, thinking)]?.value
          : undefined
      }}
      onValueChange={({ providerId, modelId, level }) => {
        const next = listedModel(models, providerId, modelId)
        if (!next) return
        // Every pick of a model is passed on, the one shown too: while another
        // client's change is still arriving, choosing the shown model is what
        // keeps it, and the application decides whether anything must change.
        if (onModelChange) {
          onModelChange({ provider: next.provider, modelId: next.modelId })
        } else if (next.provider !== value?.provider || next.modelId !== value?.modelId) {
          return
        }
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
  const all = catalogueGroups(models, useMockedAgents(), levelled)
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
      swipeLevels={levelled}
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
    />
  )
}
