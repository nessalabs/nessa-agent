import { agentChoice, type AgentId } from "../../onboarding/model/onboarding"

/** Local submission causality is relative to an observed input identity, never a clock. */
export type ObservedInput = string | null

/** An agent whose sign-in the card can ask for: a described one that needs
 * signing in. The command that signs it in is owned by the native login
 * launcher alone. */
export type SignInAgent = AgentId

/** The agent the sign-in card is for; any other agent, or none, has no card. */
export function signInProvider(agent: string | undefined): SignInAgent | undefined {
  return agent !== undefined && agentChoice(agent)?.description.needsSignIn
    ? agent
    : undefined
}

/** The id of the light the card glows with for `agent`. */
export function signInArt(agent: SignInAgent): string | undefined {
  return agentChoice(agent)?.description.signInArt
}

/** The name the card shows for `agent`. */
export function signInName(agent: SignInAgent): string {
  return agentChoice(agent)?.name ?? agent
}

/** `null` captures no published input; an absent field is a projected, nonlocal input.
 * One recovery owner for both surfaces, including inputs published as pending. */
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
