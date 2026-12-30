import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
  type CSSProperties,
  type RefObject,
} from "react"
import { ChevronDown, Zap } from "lucide-react"
import type { AgentId } from "../../onboarding/model/onboarding"
import type {
  ModelLevelPickerGroup,
  ModelLevelPickerProps,
} from "@nessa-ui/react/model-level-picker"
import { lazyCode } from "../lazy/lazy-code"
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

type PickerModule = typeof import("@nessa-ui/react/model-level-picker")

const pickerCode = lazyCode(
  "Model picker",
  () => import("@nessa-ui/react/model-level-picker"),
)

export function LazyModelLevelPicker({
  code = pickerCode,
  onReload = () => window.location.reload(),
  ...props
}: ModelLevelPickerProps & {
  code?: Pick<
    ReturnType<typeof lazyCode<PickerModule>>,
    "request" | "loaded" | "subscribe" | "load"
  >
  onReload?: () => void
}) {
  const Loaded = useSyncExternalStore(
    code.subscribe,
    () => code.loaded()?.ModelLevelPicker,
  )
  const loadFailed = useSyncExternalStore(
    code.subscribe,
    () => code.load().kind === "failed",
  )
  const [wantedOpen, setWantedOpen] = useState(false)
  const [showFailure, setShowFailure] = useState(false)
  const triggerRef = useRef<HTMLButtonElement | null>(null)
  const restoreFocus = useRef(false)
  const {
    ref: forwardedRef,
    groups,
    value,
    levelFor,
    fast,
    open,
    defaultOpen,
    onOpenChange,
    disabled,
    placeholder = "Choose model",
    triggerLabel,
    className,
  } = props

  const setTriggerRef = useCallback(
    (node: HTMLButtonElement | null) => {
      triggerRef.current = node
      if (typeof forwardedRef === "function") forwardedRef(node)
      else if (forwardedRef) forwardedRef.current = node
    },
    [forwardedRef],
  )

  useEffect(() => {
    if (open !== true && defaultOpen !== true) return
    void code.request().catch(() => {
      setShowFailure(true)
      if (open === true) onOpenChange?.(false)
    })
  }, [code, open, defaultOpen, onOpenChange])

  useLayoutEffect(() => {
    if (!Loaded || !restoreFocus.current) return
    restoreFocus.current = false
    if (wantedOpen || open === true || defaultOpen === true) return
    triggerRef.current?.focus({ preventScroll: true })
  }, [Loaded, wantedOpen, open, defaultOpen])

  if (Loaded) {
    return (
      <Loaded
        {...props}
        ref={setTriggerRef}
        defaultOpen={open === undefined ? wantedOpen || defaultOpen : defaultOpen}
        onOpenChange={(next) => {
          if (!next) setWantedOpen(false)
          onOpenChange?.(next)
        }}
      />
    )
  }

  const selectedGroup = value
    ? groups.find((group) => group.id === value.providerId)
    : undefined
  const selectedModel =
    selectedGroup && value
      ? selectedGroup.models.find((model) => model.id === value.modelId)
      : undefined
  const levelValue =
    selectedModel && selectedGroup ? levelFor?.(selectedModel, selectedGroup) : undefined
  const selectedLevel =
    selectedModel?.levels?.find((level) => level.value === levelValue) ?? undefined
  const fastOn = fast !== undefined && fast.available && fast.pressed
  const rowLabel = selectedModel
    ? (selectedModel.shortLabel ?? selectedModel.label)
    : placeholder

  const failureShown = showFailure && loadFailed

  return (
    <>
      <button
        ref={setTriggerRef}
        type="button"
        data-slot="model-level-picker-trigger"
        data-state="closed"
        aria-haspopup="dialog"
        aria-expanded={false}
        disabled={disabled}
        aria-label={
          triggerLabel ??
          (selectedModel
            ? `Change model, currently ${[selectedModel.label, selectedLevel?.label, fastOn ? "Fast" : undefined].filter(Boolean).join(", ")}`
            : placeholder)
        }
        className={`inline-flex h-9 min-w-9 max-w-72 shrink items-center gap-1.5 rounded-full px-3 font-sans nessa-text-4 font-medium text-foreground outline-none transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:[outline-style:solid] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50 ${className ?? ""}`}
        onPointerEnter={() => {
          if (!disabled) void code.request().catch(() => {})
        }}
        onFocus={() => {
          restoreFocus.current = true
          if (!disabled) void code.request().catch(() => {})
        }}
        onBlur={(event) => {
          if (event.relatedTarget !== null) restoreFocus.current = false
        }}
        onClick={() => {
          if (disabled) return
          restoreFocus.current = false
          if (loadFailed) {
            setShowFailure(true)
            return
          }
          if (open === undefined) setWantedOpen(true)
          else onOpenChange?.(true)
          void code.request().catch(() => {
            setShowFailure(true)
            if (open === undefined) setWantedOpen(false)
            else onOpenChange?.(false)
          })
        }}
      >
        {selectedGroup ? (
          <span
            aria-hidden="true"
            data-slot="model-level-picker-mark"
            style={
              selectedGroup.accent
                ? ({
                    "--model-level-picker-accent": selectedGroup.accent,
                  } as CSSProperties)
                : undefined
            }
            className="flex size-4 shrink-0 items-center justify-center font-mono text-[0.6em] font-semibold text-[var(--model-level-picker-accent,var(--foreground))] [&_svg]:size-4"
          >
            {selectedGroup.icon ?? selectedGroup.label.slice(0, 2)}
          </span>
        ) : null}
        <span data-slot="model-level-picker-trigger-label" className="min-w-0 truncate">
          {rowLabel}
        </span>
        {fastOn ? (
          <Zap
            aria-hidden="true"
            data-slot="model-level-picker-trigger-fast"
            className="-ml-0.5 size-3.5 shrink-0"
            fill="currentColor"
          />
        ) : null}
        {selectedLevel ? (
          <span
            data-slot="model-level-picker-trigger-level"
            className="shrink-0 font-normal text-muted-foreground"
          >
            {selectedLevel.label}
          </span>
        ) : null}
        <ChevronDown
          aria-hidden="true"
          className="size-3.5 shrink-0 text-muted-foreground"
        />
      </button>
      {failureShown ? (
        <span
          role="alert"
          data-slot="model-level-picker-error"
          className="inline-flex items-center gap-1.5 nessa-text-2 text-destructive"
        >
          <span>Couldn’t load models.</span>
          <button
            type="button"
            className="underline underline-offset-2 hover:text-foreground"
            onClick={onReload}
          >
            Reload
          </button>
        </span>
      ) : null}
    </>
  )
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
    <LazyModelLevelPicker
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
    <LazyModelLevelPicker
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
