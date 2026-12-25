import {
  workSteps,
  type StepAgent,
  type StepPick,
  type WorkStep,
} from "../../model/step-agents"

const opus: StepPick = {
  model: { provider: "anthropic", modelId: "claude-opus-5-5" },
  level: "medium",
}
const sol: StepPick = {
  model: { provider: "openai", modelId: "gpt-6.1-sol" },
  level: "medium",
}
const neon: StepPick = {
  model: { provider: "gemini", modelId: "gemini-4-neon" },
  level: "high",
}

const suggested: Record<WorkStep, StepPick> = {
  planning: neon,
  plan_review: sol,
  work: opus,
  work_review: sol,
  docs: opus,
}

/** What a gateway with Claude, Codex and Antigravity suggests for each step. */
export const sampleStepAgents: readonly StepAgent[] = workSteps.map((step) => ({
  step,
  suggested: suggested[step],
  used: suggested[step],
}))
