import type { AgentAccountListResult } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { gatewaySignIn, type SignInAccounts, type SignInCommand } from "./gateway-sign-in"

const resolved: SignInCommand = {
  program: "/opt/claude/bin/claude",
  args: ["auth", "login"],
  environment: [],
}

function accounts(kind: string, answer: () => Promise<SignInCommand>) {
  const asked: string[] = []
  const listed = {
    accounts: [
      { id: "claude-default", agent: "claude", kind, isDefault: true },
      { id: "codex-default", agent: "codex", kind: "default", isDefault: true },
    ],
  } as unknown as AgentAccountListResult
  const client: SignInAccounts = {
    agentAccounts: {
      list: () => Promise.resolve(listed),
      signInCommand: (agent, account) => {
        asked.push(`${agent}/${account}`)
        return answer()
      },
    },
  }
  return { client, asked }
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
    const { client, asked } = accounts("default", () => Promise.resolve(resolved))
    const opened = terminal()
    const signIn = gatewaySignIn(() => client, opened)
    expect(await signIn.available("claude")).toBe(true)
    await signIn.signIn("claude")
    expect(asked).toEqual(["claude/claude-default", "claude/claude-default"])
    expect(opened.opened).toEqual([["claude", resolved]])
  })

  it("offers none for a default account kept in a folder", async () => {
    const { client, asked } = accounts("folder", () => Promise.resolve(resolved))
    const opened = terminal()
    const signIn = gatewaySignIn(() => client, opened)
    expect(await signIn.available("claude")).toBe(false)
    await expect(signIn.signIn("claude")).rejects.toThrow()
    expect(asked).toEqual([])
    expect(opened.opened).toEqual([])
  })

  it("offers none when the gateway refuses, as it does for a third-party provider", async () => {
    const { client } = accounts("default", () =>
      Promise.reject(new Error("agent_signs_in_with_its_provider")),
    )
    const opened = terminal()
    const signIn = gatewaySignIn(() => client, opened)
    expect(await signIn.available("claude")).toBe(false)
    await expect(signIn.signIn("claude")).rejects.toThrow(
      "agent_signs_in_with_its_provider",
    )
    expect(opened.opened).toEqual([])
  })

  it("offers none without a gateway or without a terminal", async () => {
    const { client, asked } = accounts("default", () => Promise.resolve(resolved))
    expect(await gatewaySignIn(() => undefined, terminal()).available("claude")).toBe(
      false,
    )
    expect(await gatewaySignIn(() => client, terminal(false)).available("claude")).toBe(
      false,
    )
    expect(asked).toEqual([])
  })
})
