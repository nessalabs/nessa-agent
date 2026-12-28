import { agentChoice, type AgentId } from "../../../onboarding/model/onboarding"

export type MachineSetupStepKind =
  "creating" | "waking" | "installing" | "connecting" | "starting"

export interface MachineSetupStep {
  readonly step: MachineSetupStepKind
  readonly startedAtMs: number
  readonly endedAtMs?: number
}

export interface MachineSetup {
  readonly state: "running" | "ready" | "failed"
  readonly executionId?: string
  readonly steps: readonly MachineSetupStep[]
}

export function setupStepLabel(step: MachineSetupStepKind, agent?: string): string {
  switch (step) {
    case "creating":
      return "Setting up container"
    case "waking":
      return "Waking container"
    case "installing":
      return "Installing Nessa"
    case "connecting":
      return "Connecting"
    case "starting": {
      const name = agent === undefined ? undefined : agentChoice(agent as AgentId)?.name
      return name ? `Starting ${name}` : "Starting agent"
    }
  }
}

export function runningSetup(
  setups: readonly MachineSetup[] | undefined,
): MachineSetup | undefined {
  return setups?.find((setup) => setup.state === "running" && setup.steps.length > 0)
}

export const SETUP_WORTH_A_LINE_MS = 2000

export function setupTookMs(setup: MachineSetup): number {
  const first = setup.steps[0]
  const last = setup.steps[setup.steps.length - 1]
  if (!first || !last) return 0
  return Math.max(0, (last.endedAtMs ?? last.startedAtMs) - first.startedAtMs)
}

export function setupReadyLabel(setup: MachineSetup): string {
  return `Container ready in ${Math.max(1, Math.round(setupTookMs(setup) / 1000))}s`
}

export function setupFailedFor(
  setups: readonly MachineSetup[] | undefined,
  executionId: string,
  answered = true,
): boolean {
  return (
    setups?.some(
      (setup) =>
        setup.state === "failed" &&
        (setup.executionId === executionId ||
          (!answered && setup.executionId === undefined)),
    ) ?? false
  )
}
