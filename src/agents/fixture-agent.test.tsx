// @vitest-environment jsdom
import * as React from "react"
import { createRoot, type Root } from "react-dom/client"
import type { AgentDescription, AgentsListDetailsResult } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import compiled from "../../protocol/defaults/agents-described.json"

vi.mock("../host", () => ({
  host: { kind: "browser" },
  loadShortcuts: async () => null,
  matchesAccelerator: () => false,
  onSummoned: async () => () => undefined,
  gatewayStartup: async () => ({ revision: 1, state: "ready" }),
  onGatewayStartup: async () => () => undefined,
  retryGatewayStartup: async () => undefined,
}))
vi.mock("../onboarding/ui/sound", () => ({ playCue: () => undefined }))

import { MARKS } from "./vendors/marks"
import { PLAIN_LIGHT, SIGN_IN_LIGHT } from "./vendors/sign-in-art"
import { defaultComposerModel, groupByProvider } from "../desktop/model/composer-options"
import { catalogModels, type ModelCatalog } from "../desktop/model/model-catalog"
import { fixtureCatalog } from "../desktop/workspace/adapters/in-memory/fixture-catalog"
import { ModelMark } from "../desktop/ui/catalogue-model-picker"
import {
  beginOnboarding,
  learnAgents,
  startAgentChoice,
} from "../onboarding/model/onboarding"
import { Onboarding } from "../onboarding/ui/onboarding"
import { ProviderSignInCard } from "../provider-authentication/ui/provider-sign-in"
import { newDraft, profileAgents, withModel } from "../desktop/teams/model/team-profiles"

const quokka = {
  kind: "standard-acp",
  enabled: true,
  launch: { program: "quokka", arguments: ["acp"], launchDigest: "0".repeat(64) },
  name: "quokka",
  displayName: "Quokka",
  needsSignIn: true,
  accountKinds: ["default"],
  credential: "native",
  nativeHooks: false,
  hasMock: false,
  ownSignIn: false,
  terminalSignIn: "quokka sign-in",
  usageLimits: false,
  offeredAtSetup: true,
  catalogProvider: "quokka",
  modelMaker: "Quokka",
  runsTeamProfiles: false,
  mark: "quokka",
  signInArt: "quokka",
  terminalApps: [],
  composerDefaultModel: "quokka-one",
} satisfies AgentDescription

const described = { ...compiled, agents: [...compiled.agents, quokka] }

const withQuokka: ModelCatalog = {
  ...fixtureCatalog,
  agents: [
    ...fixtureCatalog.agents,
    {
      agent: "quokka",
      models: [
        {
          modelId: "quokka-one",
          displayName: "Quokka One",
          reasoning: null,
          fastMode: false,
          maxContextWindowTokens: 200000,
        },
      ],
    },
  ],
}

let root: Root
let container: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  window.matchMedia ??= (() => ({
    matches: false,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  })) as unknown as typeof window.matchMedia
  Element.prototype.animate ??= (() => ({
    finished: Promise.resolve(),
    cancel: () => undefined,
  })) as unknown as typeof Element.prototype.animate
  learnAgents(described as AgentsListDetailsResult)
  container = document.createElement("div")
  document.body.append(container)
  root = createRoot(container)
})

afterEach(async () => {
  await React.act(async () => root.unmount())
  container.remove()
})

const render = (node: React.ReactNode) => React.act(async () => root.render(node))

describe("AGENT-002: an agent only the gateway describes", () => {
  it("has no art of its own in the desktop", () => {
    expect(Object.hasOwn(MARKS, "quokka")).toBe(false)
    expect(Object.hasOwn(SIGN_IN_LIGHT, "quokka")).toBe(false)
  })

  it("is offered in setup, drawn with its monogram", async () => {
    const noop = () => undefined
    await render(
      <Onboarding
        state={startAgentChoice(beginOnboarding())}
        gatewayStartup={{ revision: 1, state: "ready" }}
        platform="linux"
        onBegin={noop}
        onChoose={noop}
        onConfirm={noop}
        onFinish={noop}
        onRecheck={noop}
        onRetryGateway={noop}
      />,
    )
    const group = container.querySelector('[role="group"][aria-label="Agent"]')
    const option = [...(group?.querySelectorAll("button") ?? [])].find((button) =>
      button.textContent?.includes("Quokka"),
    )
    expect(option).toBeDefined()
    const drawn = [...(option?.querySelectorAll("path") ?? [])].map((path) =>
      path.getAttribute("d"),
    )
    const published = Object.values(MARKS).map((mark) => mark.path)
    expect(drawn.filter((d) => published.includes(d ?? ""))).toEqual([])
  })

  it("names its catalog provider in the model picker, drawn with its monogram", async () => {
    const models = catalogModels(withQuokka)
    const quokka = groupByProvider(models).find((provider) => provider.id === "quokka")
    expect(quokka?.label).toBe("Quokka")
    expect(quokka?.models.map((model) => model.modelId)).toEqual(["quokka-one"])
    expect(defaultComposerModel(models)?.modelId).toBe("claude-opus-5")
    await render(<ModelMark provider="quokka" models={models} />)
    expect(container.textContent).toBe("Q")
  })

  it("signs in on the plain light", async () => {
    await render(<ProviderSignInCard provider="quokka" />)
    const mark = container.querySelector<HTMLElement>(".agent-mark-card-mark")
    expect(mark?.style.getPropertyValue("--sign-in-halo")).toBe(PLAIN_LIGHT.halo)
    expect(container.textContent).toContain("Quokka")
  })
})

describe("AGENT-039: a standard agent never runs a team profile", () => {
  it("offers only the agents the gateway describes as running team profiles", () => {
    expect(profileAgents()).toEqual(["claude", "codex"])
    const models = catalogModels(withQuokka)
    const draft = newDraft(models)
    expect(withModel(draft, { provider: "quokka", modelId: "quokka-one" })).toBe(draft)
  })
})
