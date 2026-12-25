import { answeringClient, refusing } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { gatewaySignIn, type SignInCommand } from "./gateway-sign-in"

const resolved: SignInCommand = {
  program: "/opt/claude/bin/claude",
  args: ["auth", "login"],
  environment: [],
}

const claudeAccount = "acct_aaaaaaaaaa"

function accounts(kind: "default" | "folder", answer: () => SignInCommand) {
  const account = (agent: string, of: "default" | "folder", accountId: string) => ({
    accountId,
    agent,
    label: "Default",
    kind: of,
    isDefault: true,
    state: "active" as const,
    signIn: "signedIn" as const,
    keySet: false,
    revision: 1,
  })
  const { calls, asked } = answeringClient({
    "agentAccounts.list": () => ({
      items: [
        account("claude", kind, claudeAccount),
        account("codex", "default", "acct_bbbbbbbbbb"),
      ],
    }),
    "agentAccounts.getSignInCommand": answer,
  })
  const commands = () =>
    asked
      .filter(({ method }) => method === "agentAccounts.getSignInCommand")
      .map(({ params }) => params)
  return { calls, commands }
}

function terminal(available = true) {
  const opened: [string, SignInCommand][] = []
  return {
    opened,
    open: (provider: string, command: SignInCommand) => {
      opened.push([provider, command])
      return Promise.resolve()
    },
    available: () => Promise.resolve(available),
  }
}

describe("HOSTRT-010 terminal sign-in through the gateway", () => {
  it("opens the program the gateway resolved for the person's default account", async () => {
    const { calls, commands } = accounts("default", () => resolved)
    const opened = terminal()
    const signIn = gatewaySignIn(() => calls, opened)
    expect(await signIn.available("claude")).toBe(true)
    await signIn.signIn("claude")
    const asked = { agent: "claude", accountId: claudeAccount }
    expect(commands()).toEqual([asked, asked])
    expect(opened.opened).toEqual([["claude", resolved]])
  })

  it("offers none for a default account kept in a folder", async () => {
    const { calls, commands } = accounts("folder", () => resolved)
    const opened = terminal()
    const signIn = gatewaySignIn(() => calls, opened)
    expect(await signIn.available("claude")).toBe(false)
    await expect(signIn.signIn("claude")).rejects.toThrow()
    expect(commands()).toEqual([])
    expect(opened.opened).toEqual([])
  })

  it("offers none when the gateway refuses, as it does for a third-party provider", async () => {
    const { calls } = accounts("default", () => {
      throw refusing("agent_signs_in_with_its_provider")
    })
    const opened = terminal()
    const signIn = gatewaySignIn(() => calls, opened)
    expect(await signIn.available("claude")).toBe(false)
    await expect(signIn.signIn("claude")).rejects.toThrow(
      "agent_signs_in_with_its_provider",
    )
    expect(opened.opened).toEqual([])
  })

  it("offers none without a gateway or without a terminal", async () => {
    const { calls, commands } = accounts("default", () => resolved)
    expect(await gatewaySignIn(() => undefined, terminal()).available("claude")).toBe(
      false,
    )
    expect(await gatewaySignIn(() => calls, terminal(false)).available("claude")).toBe(
      false,
    )
    expect(commands()).toEqual([])
  })
})
