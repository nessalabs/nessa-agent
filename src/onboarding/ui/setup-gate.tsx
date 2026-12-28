import * as React from "react"
import { BloomField } from "@nessa-ui/react/bloom-field"
import { Button } from "@nessa-ui/react/button"
import { FailureState } from "@nessa-ui/react/failure-art"
import {
  AgentShowcase,
  CannotStartArt,
  cannotStart,
  Onboarding,
  SETUP_HEADING_ID,
  showsPicker,
} from "./onboarding"
import { SetupChrome } from "./setup-chrome"
import { useIntroSound } from "./use-intro-sound"
import { useOnboarding } from "./use-onboarding"
import { useSetupHandoff } from "./use-setup-handoff"
import { useOpening } from "./use-opening"
import { useSetupFlight } from "./use-setup-flight"
import type { AgentApiKeySink, AgentReadinessSource } from "../application/ports"
import type { SetupRecovery } from "../application/setup-recovery"
import { isOnboardingCompleted, type OnboardingState } from "../model/onboarding"
import { FIELD_COLORS, FIELD_GROUND, setupField } from "../model/opening"
import "./setup.css"

export function HandoffFailed({
  recovery,
  onRetry,
  onSaveAgain,
  onClose,
  closeFailed,
  ref,
}: {
  recovery: SetupRecovery
  onRetry: () => void
  onSaveAgain: () => void
  onClose: () => void
  closeFailed: boolean
  ref?: React.Ref<HTMLDivElement>
}) {
  return (
    <div className="nessa-setup-sheet">
      <div
        ref={ref}
        role="alertdialog"
        aria-modal="true"
        aria-label={recovery.heading}
        tabIndex={-1}
        className="nessa-setup-alert flex flex-col items-center justify-center overflow-y-auto bg-background text-foreground outline-none"
      >
        <FailureState
          title={recovery.heading}
          description={
            <span role="status" aria-live="polite">
              {closeFailed
                ? "Quit Nessa from the menu bar to close it."
                : recovery.detail}
            </span>
          }
          action={
            <div className="flex flex-wrap items-center justify-center gap-2">
              <Button
                variant={recovery.offer ? "ghost" : "outline"}
                size="sm"
                onClick={onClose}
              >
                Close this window
              </Button>
              {recovery.offer === "hand-over-again" ? (
                <Button variant="tinted" size="sm" onClick={onRetry}>
                  Try again
                </Button>
              ) : null}
              {recovery.offer === "save-again" ? (
                <Button variant="tinted" size="sm" onClick={onSaveAgain}>
                  Save again
                </Button>
              ) : null}
            </div>
          }
        />
      </div>
    </div>
  )
}

export function SetupGate({
  agents,
  apiKeys,
  children,
  onHandOver,
}: {
  agents: AgentReadinessSource
  apiKeys?: AgentApiKeySink
  children?: React.ReactNode
  onHandOver?: (agent: string) => void
}) {
  const onboarding = useOnboarding(agents)
  const beat = useOpening()
  useIntroSound(onboarding.active && beat !== "waiting")
  const completed = isOnboardingCompleted(onboarding.state)
  const shell = React.useRef<HTMLDivElement>(null)
  const { flying } = useSetupFlight(completed, shell)
  const onScreen = onboarding.active || flying
  const finishedOn = completed ? onboarding.state.agent : undefined
  const handoff = useSetupHandoff(onScreen, completed, finishedOn)

  React.useEffect(() => {
    if (onScreen || finishedOn === undefined) return
    onHandOver?.(finishedOn)
  }, [onScreen, finishedOn, onHandOver])

  const lastShown = React.useRef<OnboardingState>(onboarding.state)
  if (onboarding.active) lastShown.current = onboarding.state
  const shown = lastShown.current

  const picking = showsPicker(shown, onboarding.gatewayStartup)
  const failed = cannotStart(shown, onboarding.gatewayStartup)
  const field = setupField(beat)

  if (!onScreen) {
    if (children !== undefined) return <>{children}</>
    if (handoff.recovery) {
      return (
        <HandoffFailed
          ref={handoff.dialog}
          recovery={handoff.recovery}
          onRetry={handoff.retry}
          onSaveAgain={handoff.saveAgain}
          onClose={handoff.close}
          closeFailed={handoff.closeFailed}
        />
      )
    }
    return null
  }
  return (
    <div className="nessa-setup-sheet">
      <div
        ref={shell}
        role="dialog"
        aria-modal="true"
        aria-labelledby={SETUP_HEADING_ID}
        className="nessa-setup-window"
        data-step={shown.step}
        data-beat={beat}
        data-leaving={flying ? "" : undefined}
        inert={flying}
      >
        <BloomField
          aria-hidden="true"
          className="nessa-setup-field"
          ground={FIELD_GROUND}
          colors={FIELD_COLORS}
          spread={field.spread}
          clear={field.clear}
          x={field.x}
        />
        <SetupChrome
          onBack={onboarding.canGoBack && !flying ? onboarding.back : undefined}
          onClose={flying ? undefined : onboarding.dismiss}
        />
        <Onboarding
          state={shown}
          open={beat === "open" && !flying}
          apiKeys={apiKeys}
          accelerator={onboarding.accelerator}
          onBegin={onboarding.begin}
          onChoose={onboarding.choose}
          onConfirm={onboarding.confirm}
          onFinish={onboarding.finish}
          onAcceptLinger={onboarding.acceptLinger}
          lingerPending={onboarding.lingerPending}
          onRecheck={onboarding.recheck}
          onRetryGateway={onboarding.retryGatewayStartup}
          gatewayStartup={onboarding.gatewayStartup}
          checking={onboarding.checking}
          platform={onboarding.platform}
        />
        <div
          aria-hidden="true"
          className="nessa-setup-art"
          data-showing={picking ? "" : undefined}
          data-tauri-drag-region
        >
          {beat === "open" ? <AgentShowcase chosen={shown.agent} /> : null}
          {beat === "open" && failed ? <CannotStartArt /> : null}
        </div>
      </div>
    </div>
  )
}
