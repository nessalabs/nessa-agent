/** Local submission causality is relative to an observed input identity, never a clock. */
export type ObservedInput = string | null

/** Every agent whose sign-in the card can ask for. */
export type SignInAgent = "claude" | "codex" | "opencode" | "kiro"

/**
 * The one table of what the card says for each agent: its name and the
 * command that signs it in again where it runs.
 */
export const SIGN_IN_AGENTS: Readonly<
  Record<SignInAgent, { readonly name: string; readonly command: string }>
> = {
  claude: { name: "Claude", command: "claude auth login" },
  codex: { name: "Codex", command: "codex login" },
  opencode: { name: "OpenCode", command: "opencode auth login" },
  kiro: { name: "Kiro", command: "kiro-cli login" },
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
