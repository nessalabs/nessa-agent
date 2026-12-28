import { agentChoice, type AgentId } from "../../onboarding/model/onboarding"

export type ObservedInput = string | null

export type SignInAgent = AgentId

export function signInProvider(agent: string | undefined): SignInAgent | undefined {
  return agent !== undefined && agentChoice(agent)?.description.needsSignIn
    ? agent
    : undefined
}

export function signInArt(agent: SignInAgent): string | undefined {
  return agentChoice(agent)?.description.signInArt
}

export function signInName(agent: SignInAgent): string {
  return agentChoice(agent)?.name ?? agent
}

export function offersAuthenticationRecovery(
  refusedInput: string | undefined,
  publishedInput: string | undefined,
  localInputs: readonly { observedInput?: ObservedInput }[],
): boolean {
  return (
    refusedInput !== undefined &&
    refusedInput === publishedInput &&
    !localInputs.some((input) => input.observedInput === publishedInput)
  )
}
