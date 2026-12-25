import type {
  AgentAccountsListResult,
  AgentAccountsGetSignInCommandResult,
  ClientGroups,
} from "@nessa/client/internal"
import type { SignInAgent } from "../model/recovery"

export type SignInCommand = AgentAccountsGetSignInCommandResult

export type SignInCalls = Pick<ClientGroups, "agents">

export interface TerminalSignIn {
  open(provider: SignInAgent, command: SignInCommand): Promise<void>
  available(): Promise<boolean>
}

export interface GatewaySignIn {
  signIn(provider: SignInAgent): Promise<void>
  available(provider: SignInAgent): Promise<boolean>
}

function defaultAccount(listed: AgentAccountsListResult, provider: SignInAgent) {
  return listed.items.find((account) => account.agent === provider && account.isDefault)
}

export function gatewaySignIn(
  calls: () => SignInCalls | undefined,
  terminal: TerminalSignIn,
): GatewaySignIn {
  const command = async (provider: SignInAgent): Promise<SignInCommand | undefined> => {
    const held = calls()
    if (held === undefined) return undefined
    const chosen = defaultAccount(await held.agents.listAccounts(), provider)
    if (chosen === undefined || chosen.kind !== "default") return undefined
    return held.agents.getAccountSignInCommand({
      agent: provider,
      accountId: chosen.accountId,
    })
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
