import * as React from "react"
import "./setup.css"
import type { AgentApiKeySink } from "../application/ports"
import { AgentApiKeyAuditWarning, useAgentApiKeySave } from "./agent-api-key-save"
import { AgentApiKeyForm } from "./agent-api-key-form"
import {
  Check,
  CircleAlert,
  CircleDashed,
  CircleHelp,
  Clock,
  KeyRound,
  LoaderCircle,
  Settings,
  Unplug,
} from "lucide-react"
import { AgentMark } from "./agent-mark"
import { Keycaps } from "./keycaps"
import { useHeldKeys } from "./use-held-keys"
import type { RuntimeCopy } from "../../host"
import type { GatewayStartupStatus } from "../../startup/application/gateway-startup"
import { COULD_NOT_START } from "../../startup/application/copy"
import type { ShortcutPlatform } from "../model/shortcut-display"
import { AgentBackdrop } from "@nessa-ui/react/agent-card"
import {
  AgentFigure,
  agentFigureKinds,
  type AgentFigureKind as FigureId,
} from "@nessa-ui/react/agent-figure/agent-figure"
import { Button } from "@nessa-ui/react/button"
import { StepDots } from "@nessa-ui/react/step-dots"
import {
  agentChoice,
  setupAgents,
  agentReadiness,
  isChoosable,
  type AgentId,
  type AgentReadiness,
  type AgentReadinessFailure,
  type OnboardingState,
} from "../model/onboarding"
import type { LingerShown, LingerView } from "../model/linger"

export const SETUP_HEADING_ID = "nessa-setup-heading"

const PANE_BUTTON = "h-11 w-full rounded-full nessa-text-3 font-medium"

const PANE_PILL = "h-11 self-start rounded-full px-6 nessa-text-3 font-medium"

const OPTION =
  "flex w-full items-center gap-3 rounded-xl border border-border bg-card/55 px-3 py-2.5 text-left transition-[background-color,border-color,box-shadow] outline-none hover:bg-card/85 focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/40 aria-pressed:border-foreground/55 aria-pressed:bg-card aria-pressed:shadow-md"

const PANE_HEADING = "nessa-setup-display font-semibold text-foreground"

const DOTTED_STEPS = ["welcome", "agent", "summon"] as const

function dotFor(step: OnboardingState["step"]): number {
  if (step === "linger" || step === "done") return DOTTED_STEPS.length - 1
  return DOTTED_STEPS.indexOf(step)
}

function summonHeading(state: OnboardingState, configured: boolean) {
  if (!configured) return "No summon shortcut is set"
  if (state.summonTaught) return "That’s all it takes"
  if (state.summon === "shown") return "Press it again to hide"
  if (state.summon === undefined) return "Try it now"
  return "Summon it from anywhere"
}

const SetupPane = React.forwardRef<
  HTMLDivElement,
  { step: OnboardingState["step"]; children: React.ReactNode }
>(function SetupPane({ step, children }, ref) {
  return (
    <div ref={ref} tabIndex={-1} className="nessa-setup-pane dark">
      <StepDots
        className="nessa-setup-dots"
        count={DOTTED_STEPS.length}
        current={dotFor(step)}
      />
      <div className="my-auto flex flex-col gap-4 pt-3">{children}</div>
    </div>
  )
})

type ReadinessNote = { text: string; Icon: typeof Check; spin?: boolean }

function readinessNote(
  readiness: AgentReadiness,
  failure: AgentReadinessFailure | undefined,
  startup: GatewayStartupStatus,
): ReadinessNote | undefined {
  if (startup.state === "starting") {
    return { text: "Starting Nessa…", Icon: LoaderCircle, spin: true }
  }
  if (readiness === "ready") return undefined
  if (readiness === "not-supported") return { text: "Coming soon", Icon: Clock }
  if (readiness === "needs-authentication") {
    return { text: "Needs sign-in", Icon: KeyRound }
  }
  if (readiness === "not-installed") return { text: "Not installed", Icon: CircleDashed }
  if (readiness === "unverified") return { text: "Couldn’t verify", Icon: CircleAlert }
  if (readiness === "not-configured") {
    return { text: "Not set up here", Icon: Settings }
  }
  if (failure === "unreachable") return { text: "Can’t reach Nessa", Icon: Unplug }
  if (failure === "unreadable") return { text: "Unexpected answer", Icon: CircleHelp }
  return { text: "Checking…", Icon: LoaderCircle, spin: true }
}

function runtimeCopyValue(progress: RuntimeCopy): number {
  const total = progress.bytesTotal > 0 ? progress.bytesTotal : progress.filesTotal
  const completed =
    progress.bytesTotal > 0 ? progress.bytesCompleted : progress.filesCompleted
  if (total === 0) return 0
  const percent = Math.min(100, Math.round((completed / total) * 100))
  if (progress.state === "copying" && percent === 100) return 99
  return percent
}

function RuntimeCopyBar({ progress }: { progress?: RuntimeCopy }) {
  if (progress?.state !== "copying") return null
  const value = runtimeCopyValue(progress)
  return (
    <progress
      aria-label="Preparing the private runtime"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={value}
      max={100}
      value={value}
      className="h-1.5 w-full"
    />
  )
}

function AgentOption({
  id,
  name,
  readiness,
  failure,
  startup,
  selected,
  onSelect,
}: {
  id: AgentId
  name: string
  readiness: AgentReadiness
  failure: AgentReadinessFailure | undefined
  startup: GatewayStartupStatus
  selected: boolean
  onSelect: (id: AgentId) => void
}) {
  const note = readinessNote(readiness, failure, startup)
  return (
    <button
      type="button"
      aria-pressed={selected}
      aria-disabled={note ? true : undefined}
      aria-label={note ? `${name}, ${note.text.toLowerCase()}` : name}
      onClick={() => {
        if (note) return
        onSelect(id)
      }}
      className={`group ${OPTION} aria-disabled:cursor-default aria-disabled:opacity-60`}
    >
      <span className="flex size-8 shrink-0 items-center justify-center text-foreground">
        <AgentMark id={id} name={name} />
      </span>
      <span className="nessa-text-4 font-medium text-foreground">{name}</span>
      {note ? (
        <span
          aria-hidden="true"
          className="ml-auto nessa-text-2 whitespace-nowrap text-muted-foreground"
        >
          {note.text}
        </span>
      ) : null}
      <span
        className={`${note ? "" : "ml-auto "}flex size-5 shrink-0 items-center justify-center`}
      >
        {note ? (
          <note.Icon
            aria-hidden
            className={`size-4 text-muted-foreground${note.spin ? " animate-spin" : ""}`}
          />
        ) : (
          <span
            className={
              selected
                ? "flex size-5 shrink-0 items-center justify-center rounded-full border border-foreground bg-foreground text-background transition-colors"
                : "flex size-5 shrink-0 items-center justify-center rounded-full border border-border transition-colors"
            }
          >
            {selected ? <Check aria-hidden className="size-3.5 stroke-[2.5]" /> : null}
          </span>
        )}
      </span>
    </button>
  )
}

function lingerCopy(shown: LingerShown): { heading: string; detail: string } {
  switch (shown) {
    case "offer":
      return {
        heading: "Keep Nessa running when you log out?",
        detail: "The gateway stops when you log out.",
      }
    case "enabled":
      return {
        heading: "Nessa keeps running when you log out",
        detail: "The gateway keeps running after you log out.",
      }
    case "refused":
      return {
        heading: "Nessa runs while you are signed in",
        detail: "Staying on after logout was not turned on.",
      }
    case "failed":
      return {
        heading: "Nessa runs while you are signed in",
        detail: "Nessa could not turn that on.",
      }
    case "unsupported":
      return {
        heading: "Nessa cannot stay running after you log out",
        detail: "This system has no login service to ask.",
      }
    case "not-applicable":
      return {
        heading: "Nessa could not confirm that",
        detail: "Login did not say whether this account lingers.",
      }
  }
}

export const LingerStep = React.forwardRef<
  HTMLDivElement,
  {
    view: LingerView | undefined
    pending: boolean
    onAccept: () => void
    onFinish: () => void
  }
>(function LingerStep({ view, pending, onAccept, onFinish }, ref) {
  const shown: LingerShown = view?.shown ?? "failed"
  const claim = shown === "enabled" && !pending ? "yes" : "no"
  const { heading, detail } = lingerCopy(shown)
  const manual = shown === "refused" || shown === "failed"
  return (
    <SetupPane ref={ref} step="linger">
      <div className="flex flex-col gap-3" data-linger={shown} data-linger-claim={claim}>
        <h1 id={SETUP_HEADING_ID} className={PANE_HEADING}>
          {heading}
        </h1>
        <p
          role="status"
          aria-live="polite"
          className="nessa-text-3 text-muted-foreground"
        >
          {detail}
        </p>
        {manual ? (
          <p className="nessa-text-3 text-muted-foreground">
            You can run <code>loginctl enable-linger</code>.
          </p>
        ) : null}
      </div>
      {shown === "offer" ? (
        <>
          <Button size="lg" className={PANE_BUTTON} disabled={pending} onClick={onAccept}>
            Keep it running
          </Button>
          <Button size="lg" className={PANE_BUTTON} disabled={pending} onClick={onFinish}>
            Only while I’m signed in
          </Button>
        </>
      ) : null}
      {shown === "refused" || shown === "failed" ? (
        <>
          <Button size="lg" className={PANE_BUTTON} disabled={pending} onClick={onAccept}>
            Try again
          </Button>
          <Button size="lg" className={PANE_BUTTON} disabled={pending} onClick={onFinish}>
            Start using Nessa
          </Button>
        </>
      ) : null}
      {shown === "enabled" || shown === "unsupported" || shown === "not-applicable" ? (
        <Button size="lg" className={PANE_BUTTON} disabled={pending} onClick={onFinish}>
          Start using Nessa
        </Button>
      ) : null}
    </SetupPane>
  )
})

export function showsPicker(
  state: OnboardingState,
  gatewayStartup: GatewayStartupStatus,
): boolean {
  return (
    state.step === "agent" &&
    gatewayStartup.state !== "failed" &&
    gatewayStartup.state !== "unavailable"
  )
}

function figureOf(agent: AgentId | undefined): FigureId | undefined {
  const figure = agent === undefined ? undefined : agentChoice(agent)?.description.figure
  return agentFigureKinds.find((kind) => kind === figure)
}

function showcase(): readonly FigureId[] {
  const figures = setupAgents().flatMap((choice) => figureOf(choice.id) ?? [])
  return [...new Set(figures)]
}

const CHOSEN_PLAY_MS = 2_400

export function AgentShowcase({ chosen }: { chosen: AgentId | undefined }) {
  const figures = showcase()
  const shown: FigureId | undefined = figureOf(chosen) ?? figures[0]
  const lively = usePlayOnChange(shown)
  if (!shown) return null
  return (
    <>
      {figures.map((id) => (
        <AgentBackdrop
          key={id}
          agent={id}
          className="nessa-setup-backdrop"
          data-shown={id === shown ? "" : undefined}
        />
      ))}
      <AgentFigure
        key={shown}
        agent={shown}
        lively={lively}
        className="nessa-setup-figure"
      />
    </>
  )
}

function usePlayOnChange<T>(value: T): boolean {
  const last = React.useRef(value)
  const [playing, setPlaying] = React.useState(false)
  React.useEffect(() => {
    if (value === last.current) return
    last.current = value
    setPlaying(true)
    const timer = setTimeout(() => setPlaying(false), CHOSEN_PLAY_MS)
    return () => clearTimeout(timer)
  }, [value])
  return playing
}

export function Onboarding({
  state,
  open = true,
  apiKeys,
  gatewayStartup,
  accelerator,
  onBegin,
  onChoose,
  onConfirm,
  onFinish,
  onAcceptLinger,
  lingerPending = false,
  onRecheck,
  onRetryGateway,
  checking = false,
  platform,
  runtimeCopy,
}: {
  state: OnboardingState
  open?: boolean
  apiKeys?: AgentApiKeySink
  gatewayStartup: GatewayStartupStatus
  accelerator?: string
  platform: ShortcutPlatform
  onBegin: () => void
  onChoose: (id: AgentId) => void
  onConfirm: () => void
  onFinish: () => void
  onAcceptLinger?: () => void
  lingerPending?: boolean
  onRecheck: () => void
  onRetryGateway: () => void
  checking?: boolean
  runtimeCopy?: RuntimeCopy
}) {
  const credentials = useAgentApiKeySave(apiKeys)
  const held = useHeldKeys(state.step === "summon")
  const step = React.useRef<HTMLDivElement>(null)
  React.useEffect(() => {
    if (open) step.current?.focus()
  }, [state.step, open])

  if (state.step === "welcome") {
    return (
      <SetupPane ref={step} step={state.step}>
        <div className="flex flex-col gap-3">
          <h1 id={SETUP_HEADING_ID} className={PANE_HEADING}>
            Welcome to Nessa
          </h1>
          <p className="nessa-text-5 text-muted-foreground">Your personal sidekick</p>
          <Button size="lg" className={`mt-4 ${PANE_PILL}`} onClick={onBegin}>
            Get started
          </Button>
        </div>
      </SetupPane>
    )
  }

  if (state.step === "summon") {
    const heading = summonHeading(state, Boolean(accelerator))
    const taught = state.summonTaught === true || !accelerator
    return (
      <SetupPane ref={step} step={state.step}>
        <h1 id={SETUP_HEADING_ID} className={`nessa-setup-arrive ${PANE_HEADING}`}>
          {heading}
        </h1>
        <p role="status" aria-live="polite" className="sr-only">
          {heading}
        </p>
        {accelerator ? (
          <Keycaps
            keys={accelerator}
            platform={platform}
            pressed={state.summon}
            held={held}
          />
        ) : null}
        {taught ? (
          <Button
            size="lg"
            className={`nessa-setup-arrive ${PANE_PILL}`}
            onClick={onFinish}
          >
            Start using Nessa
          </Button>
        ) : (
          <Button
            variant="ghost"
            size="lg"
            onClick={onFinish}
            className={`nessa-setup-arrive ${PANE_PILL} -ml-3 text-muted-foreground`}
          >
            Skip this step
          </Button>
        )}
      </SetupPane>
    )
  }

  if (state.step === "linger") {
    return (
      <LingerStep
        ref={step}
        view={state.linger}
        pending={lingerPending}
        onAccept={onAcceptLinger ?? (() => {})}
        onFinish={onFinish}
      />
    )
  }

  if (!showsPicker(state, gatewayStartup)) {
    return (
      <SetupPane ref={step} step={state.step}>
        <div role="status" aria-live="polite" className="flex flex-col gap-3">
          <span className="flex size-11 items-center justify-center rounded-full border border-border bg-card text-foreground">
            <CircleAlert aria-hidden className="size-5" />
          </span>
          <h1 id={SETUP_HEADING_ID} className={PANE_HEADING}>
            {COULD_NOT_START}
          </h1>
        </div>
        <Button size="lg" className={PANE_BUTTON} onClick={onRetryGateway}>
          Try starting Nessa again
        </Button>
      </SetupPane>
    )
  }

  const stuck =
    gatewayStartup.state !== "starting" &&
    !setupAgents().some((choice) => isChoosable(state, choice.id))
  return (
    <SetupPane ref={step} step={state.step}>
      <h1 id={SETUP_HEADING_ID} className={PANE_HEADING}>
        Choose an agent
      </h1>
      <RuntimeCopyBar progress={runtimeCopy} />
      <div role="group" aria-label="Agent" className="flex flex-col gap-2">
        {setupAgents().map((choice) => {
          const readiness = agentReadiness(state, choice.id)
          const keyAgent =
            choice.description.credential === "kept" ? choice.id : undefined
          const canSaveApiKey =
            keyAgent !== undefined &&
            readiness === "needs-authentication" &&
            apiKeys !== undefined &&
            (gatewayStartup.state === "ready" || gatewayStartup.state === "unmanaged")
          return (
            <React.Fragment key={choice.id}>
              <AgentOption
                id={choice.id}
                name={choice.name}
                readiness={readiness}
                failure={state.readinessFailure}
                startup={gatewayStartup}
                selected={state.agent === choice.id}
                onSelect={onChoose}
              />
              {canSaveApiKey ? (
                <div className="flex flex-col gap-2">
                  <AgentApiKeyForm
                    agent={keyAgent}
                    agentName={choice.name}
                    onSave={credentials.save}
                    onSaved={onRecheck}
                  />
                </div>
              ) : null}
            </React.Fragment>
          )
        })}
      </div>
      <AgentApiKeyAuditWarning failure={credentials.auditFailure} />
      {stuck ? (
        <p
          role="status"
          aria-live="polite"
          className="nessa-text-2 text-muted-foreground"
        >
          {state.readinessFailure
            ? "Couldn’t check your agents."
            : "Install or sign in to an agent."}
        </p>
      ) : null}
      <div className="flex flex-col gap-2">
        {stuck ? (
          <Button
            type="button"
            variant="outline"
            size="lg"
            className={PANE_BUTTON}
            disabled={checking}
            onClick={onRecheck}
          >
            {checking ? "Checking…" : "Check again"}
          </Button>
        ) : null}
        <Button
          size="lg"
          className={PANE_BUTTON}
          disabled={!state.agent}
          onClick={onConfirm}
        >
          Continue
        </Button>
      </div>
    </SetupPane>
  )
}
