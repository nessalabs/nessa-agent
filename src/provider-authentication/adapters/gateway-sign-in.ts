import type { AgentAccountsApi, AgentAccountListResult } from "@nessa/client/internal"
import type { SignInAgent } from "../model/recovery"

export type SignInCommand = Awaited<ReturnType<AgentAccountsApi["signInCommand"]>>

export interface SignInAccounts {
  readonly agentAccounts: Pick<AgentAccountsApi, "list" | "signInCommand">
}

export interface TerminalSignIn {
  open(provider: SignInAgent, command: SignInCommand): Promise<void>
  available(): Promise<boolean>
}

export interface GatewaySignIn {
  signIn(provider: SignInAgent): Promise<void>
  available(provider: SignInAgent): Promise<boolean>
}

function defaultAccount(listed: AgentAccountListResult, provider: SignInAgent) {
  return listed.accounts.find(
    (account) => account.agent === provider && account.isDefault,
  )
}

export function gatewaySignIn(
  client: () => SignInAccounts | undefined,
  terminal: TerminalSignIn,
): GatewaySignIn {
  const command = async (provider: SignInAgent): Promise<SignInCommand | undefined> => {
    const held = client()
    if (held === undefined) return undefined
    const chosen = defaultAccount(await held.agentAccounts.list(), provider)
    if (chosen === undefined || chosen.kind !== "default") return undefined
    return held.agentAccounts.signInCommand(provider, chosen.id)
  }
  return {
    async signIn(provider) {
      const resolved = await command(provider)
      if (resolved === undefined)
        throw new Error("No sign-in is offered for this agent here.")
      await terminal.open(provider, resolved)
    },
    async available(provider) {
      if (!(await terminal.available())) return false
      try {
        return (await command(provider)) !== undefined
      } catch {
        return false
      }
    },
  }
}
