// @vitest-environment jsdom
import * as React from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { ProviderSignInCard } from "./provider-sign-in"

it("keeps unsupported and superseded capability checks from enabling login", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const container = document.createElement("div")
  const root = createRoot(container)
  const onSignIn = vi.fn(async () => {})
  let confirmFirst: (value: boolean) => void = () => {}
  const first = () =>
    new Promise<boolean>((resolve) => {
      confirmFirst = resolve
    })
  let confirmNext: (value: boolean) => void = () => {}
  const next = () =>
    new Promise<boolean>((resolve) => {
      confirmNext = resolve
    })
  const button = () => {
    const found = container.querySelector("button")
    if (!found) throw new Error("Missing provider login button")
    return found
  }
  try {
    await React.act(async () =>
      root.render(
        <ProviderSignInCard provider="claude" onSignIn={onSignIn} canSignIn={first} />,
      ),
    )
    expect(button().disabled).toBe(true)
    await React.act(async () =>
      root.render(
        <ProviderSignInCard provider="claude" onSignIn={onSignIn} canSignIn={next} />,
      ),
    )
    await React.act(async () => confirmFirst(true))
    expect(button().disabled).toBe(true)
    await React.act(async () => confirmNext(false))
    expect(button().disabled).toBe(true)
    await React.act(async () => button().click())
    expect(onSignIn).not.toHaveBeenCalled()

    const supported = async () => true
    await React.act(async () =>
      root.render(
        <ProviderSignInCard provider="codex" onSignIn={onSignIn} canSignIn={supported} />,
      ),
    )
    expect(button().disabled).toBe(false)
    const unavailable = async () => {
      throw new Error("host unavailable")
    }
    await React.act(async () =>
      root.render(
        <ProviderSignInCard
          provider="codex"
          onSignIn={onSignIn}
          canSignIn={unavailable}
        />,
      ),
    )
    expect(button().disabled).toBe(true)
    await React.act(async () => button().click())
    expect(onSignIn).not.toHaveBeenCalled()
  } finally {
    await React.act(async () => root.unmount())
  }
})

it("says when sign-in could not open, and offers it again", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const container = document.createElement("div")
  const root = createRoot(container)
  const button = () => container.querySelector("button")
  try {
    await React.act(async () =>
      root.render(
        <ProviderSignInCard
          provider="claude"
          onSignIn={async () => {
            throw new Error("no browser")
          }}
          canSignIn={async () => true}
        />,
      ),
    )
    await React.act(async () => button()?.click())
    expect(container.textContent).toContain("Could not open sign-in. Try again.")
    expect(button()?.disabled).toBe(false)
  } finally {
    await React.act(async () => root.unmount())
  }
})

it("names every agent's own login and sends the refused message once on Try again", async () => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const container = document.createElement("div")
  const root = createRoot(container)
  let release: () => void = () => {}
  const onRetry = vi.fn(
    () =>
      new Promise<void>((resolve) => {
        release = resolve
      }),
  )
  const retry = () => container.querySelector<HTMLButtonElement>("button.is-quiet")
  try {
    for (const [provider, title, command] of [
      ["claude", "Your Claude login expired", "claude auth login"],
      ["codex", "Your Codex login expired", "codex login"],
      ["opencode", "Your OpenCode login expired", "opencode auth login"],
      ["kiro", "Your Kiro login expired", "kiro-cli login"],
    ] as const) {
      await React.act(async () =>
        root.render(<ProviderSignInCard provider={provider} onRetry={onRetry} />),
      )
      expect(container.querySelector("h3")?.textContent).toBe(title)
      expect(container.querySelector("code")?.textContent).toBe(command)
    }
    await React.act(async () => retry()?.click())
    expect(retry()?.disabled).toBe(true)
    await React.act(async () => retry()?.click())
    expect(onRetry).toHaveBeenCalledTimes(1)
    await React.act(async () => release())
    expect(retry()?.disabled).toBe(false)
    await React.act(async () => root.render(<ProviderSignInCard provider="claude" />))
    expect(retry()).toBeNull()
  } finally {
    await React.act(async () => root.unmount())
  }
})
