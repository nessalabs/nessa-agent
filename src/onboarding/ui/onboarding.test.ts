import * as React from "react"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it } from "vitest"

import { Onboarding } from "./onboarding"
import type { GatewayStartupStatus } from "../../startup/application/gateway-startup"
import {
  beginOnboarding,
  chooseAgent,
  confirmAgent,
  recordReadiness,
  recordReadinessFailure,
  startAgentChoice,
  type OnboardingState,
} from "../model/onboarding"

function picker(
  state: OnboardingState,
  gatewayStartup: GatewayStartupStatus = { revision: 0, state: "unmanaged" },
) {
  return renderToStaticMarkup(
    React.createElement(Onboarding, {
      state,
      gatewayStartup,
      platform: "apple" as const,
      onBegin: () => {},
      onChoose: () => {},
      onConfirm: () => {},
      onFinish: () => {},
      onRecheck: () => {},
      onRetryGateway: () => {},
    }),
  )
}

const asking = startAgentChoice(beginOnboarding())

describe("the agent picker with nothing to pick", () => {
  it.each([
    ["nobody answered", recordReadinessFailure(asking, "unreachable")],
    ["the answer was unreadable", recordReadinessFailure(asking, "unreadable")],
    [
      "Claude needs signing in",
      recordReadiness(asking, { claude: "needs-authentication" }),
    ],
    ["nothing is installed", recordReadiness(asking, { claude: "not-installed" })],
  ])("offers another ask when %s", (_reason, state) => {
    const markup = picker(state)
    expect(markup).toContain("Check again")
    expect(markup).toContain("<button")
  })

  it("says what could not be asked apart from what answered", () => {
    expect(picker(recordReadinessFailure(asking, "unreachable"))).toContain(
      "Couldn’t check your agents.",
    )
    expect(picker(recordReadiness(asking, { claude: "not-installed" }))).toContain(
      "Install or sign in to an agent.",
    )
  })

  it("does not ask again when an agent is ready to be picked", () => {
    const ready = recordReadiness(asking, { claude: "ready" })
    expect(picker(ready)).not.toContain("Check again")
    expect(chooseAgent(ready, "claude").agent).toBe("claude")
  })
})

describe("the managed gateway while setup is open", () => {
  it("offers the agents while the gateway is still starting", () => {
    const markup = picker(asking, {
      revision: 4,
      state: "starting",
      step: "preparing",
    })

    expect(markup).toContain('aria-label="Claude"')
    expect(markup).toContain('aria-label="Codex"')
    expect(markup).not.toMatch(/aria-disabled="true"[^>]*aria-label="(Claude|Codex)/)
    expect(markup).not.toContain("tarting")
    expect(markup).not.toContain("Can’t reach Nessa")
    expect(markup).not.toContain("Check again")
  })

  it.each([
    [
      "failed",
      {
        revision: 5,
        state: "failed",
        message: "Nessa’s background service could not be registered.",
      },
    ],
    [
      "could not be read",
      {
        state: "unavailable",
        message: "Nessa could not read its background service startup state.",
      },
    ],
  ] satisfies [string, GatewayStartupStatus][])(
    "shows only a retry, in place of the list, when startup %s",
    (_reason, startup) => {
      const summon = confirmAgent(chooseAgent(asking, "claude"))
      expect(picker(summon, startup)).toContain("Nessa can’t start")
      expect(picker(beginOnboarding(), startup)).toContain("Welcome to Nessa")
      const markup = picker(recordReadiness(asking, { claude: "ready" }), startup)

      expect(markup).toContain("Nessa can’t start")
      expect(markup).toMatch(/<button[^>]*>Try again<\/button>/)
      expect(markup).not.toContain("<svg")
      expect(markup).not.toContain(startup.message)
      expect(markup).not.toContain("Choose an agent")
      expect(markup).not.toContain("Continue")
    },
  )
})

describe("an agent that cannot be picked", () => {
  it("names its reason and keeps the words visible inline", () => {
    const markup = picker(recordReadiness(asking, { claude: "not-installed" }))
    expect(markup).toContain('aria-label="Claude, not installed"')
    expect(markup).toMatch(/text-muted-foreground"[^>]*>Not installed</)
    expect(markup).not.toContain("title=")
  })

  it("[AGENTMISS-003|test|unverified-note] says a found agent couldn’t be verified, not that it is missing", () => {
    const markup = picker(recordReadiness(asking, { claude: "unverified" }))
    expect(markup).toMatch(/text-muted-foreground"[^>]*>Couldn’t verify</)
    expect(markup).toContain("lucide-circle-alert")
    expect(markup).not.toContain("Not installed")
  })
})

describe("the agent picker's rows", () => {
  it("shows each supported setup agent's real mark and omits OpenCode and Local AI", () => {
    const markup = picker(
      recordReadiness(asking, { claude: "ready", codex: "ready", opencode: "ready" }),
    )
    expect(markup.match(/<path /g)?.length).toBeGreaterThanOrEqual(2)
    expect(markup).not.toContain("OpenCode")
    expect(markup).not.toContain("Local AI")
  })
})

describe("the welcome", () => {
  it("shows its whole line at once", () => {
    const markup = renderToStaticMarkup(
      React.createElement(Onboarding, {
        state: beginOnboarding(),
        gatewayStartup: { revision: 0, state: "unmanaged" },
        platform: "apple" as const,
        onBegin: () => {},
        onChoose: () => {},
        onConfirm: () => {},
        onFinish: () => {},
        onRecheck: () => {},
        onRetryGateway: () => {},
      }),
    )
    expect(markup).toMatch(/<h1[^>]*>Welcome to Nessa<\/h1>/)
    expect(markup).toContain("Your personal sidekick")
    expect(markup).toContain("Get started")
    expect(markup).toContain('aria-label="Step 1 of 3"')
  })
})
