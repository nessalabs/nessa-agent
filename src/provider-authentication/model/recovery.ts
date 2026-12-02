/** Local submission causality is relative to an observed input identity, never a clock. */
export type ObservedInput = string | null

/** Every agent whose sign-in the card can ask for. */
export type SignInAgent = "claude" | "codex" | "opencode" | "kiro"

/**
 * The name the card shows for each agent. The command that signs it in is
 * owned by the native login launcher alone.
 */
export const SIGN_IN_AGENTS: Readonly<Record<SignInAgent, { readonly name: string }>> = {
  claude: { name: "Claude" },
  codex: { name: "Codex" },
  opencode: { name: "OpenCode" },
  kiro: { name: "Kiro" },
}

/** The agent the sign-in card is for; any other agent, or none, has no card. */
export function signInProvider(agent: string | undefined): SignInAgent | undefined {
  return agent !== undefined && Object.hasOwn(SIGN_IN_AGENTS, agent)
    ? (agent as SignInAgent)
    : undefined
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
