import { describe, expect, it } from "vitest"
import { loadEnvironment } from "./environment"
import { createDependencies } from "../composition/dependencies"
import { makeStore } from "../store"
import { sendDraft } from "../conversation/adapters/store/slice"

describe("frontend environment", () => {
  it("defaults to the real backend", () => {
    expect(loadEnvironment({}).conversation.backend).toBe("local")
  })
  it("turns the permission guide trial on only for on", () => {
    expect(loadEnvironment({}).permissionGuideTrial).toBe(false)
    expect(
      loadEnvironment({ VITE_NESSA_PERMISSION_GUIDE: "on" }).permissionGuideTrial,
    ).toBe(true)
    expect(() => loadEnvironment({ VITE_NESSA_PERMISSION_GUIDE: "yes" })).toThrow()
  })
  it("sends a packaged build straight at the local gateway", () => {
    const environment = loadEnvironment({})
    expect(environment.gatewayBaseUrl).toBe("http://127.0.0.1:7420")
    expect(environment.gatewayBaseUrlOverride).toBeUndefined()
  })

  it("points a packaged dev-stage build at the dev port, not the product one", () => {
    expect(loadEnvironment({ VITE_NESSA_STAGE: "dev" }).gatewayBaseUrl).toBe(
      "http://127.0.0.1:7421",
    )
  })

  it("sends a development build at its own origin, where the proxy is", () => {
    expect(loadEnvironment({}, true).gatewayBaseUrl).toBe("")
  })

  it("takes a configured gateway as an origin, without its path", () => {
    const environment = loadEnvironment({
      VITE_NESSA_GATEWAY_URL: "https://gateway.example:8443/ignored/",
    })
    expect(environment.gatewayBaseUrl).toBe("https://gateway.example:8443")
    expect(environment.gatewayBaseUrlOverride).toBe("https://gateway.example:8443")
  })

  it.each(["127.0.0.1:7420", "ws://127.0.0.1:7420", "file:///tmp", "nonsense"])(
    "rejects %s as a gateway URL",
    (url) => {
      expect(() => loadEnvironment({ VITE_NESSA_GATEWAY_URL: url })).toThrow()
    },
  )

  it.each(["prod", "alpha"])("rejects scenarios in %s", (stage) => {
    expect(() =>
      loadEnvironment(
        {
          VITE_NESSA_STAGE: stage,
          VITE_NESSA_CONVERSATION_BACKEND: "scenario",
          VITE_NESSA_CONVERSATION_SCENARIO: "echo",
        },
        true,
      ),
    ).toThrow()
  })
  it("rejects dev scenarios in production builds", () => {
    expect(() =>
      loadEnvironment({
        VITE_NESSA_STAGE: "dev",
        VITE_NESSA_CONVERSATION_BACKEND: "scenario",
        VITE_NESSA_CONVERSATION_SCENARIO: "echo",
      }),
    ).toThrow()
  })
  it.each([
    { VITE_NESSA_STAGE: "typo" },
    { VITE_NESSA_CONVERSATION_BACKEND: "typo" },
    { VITE_NESSA_CONVERSATION_SCENARIO: "echo" },
    { VITE_NESSA_CONVERSATION_BACKEND: "scenario" },
    {
      VITE_NESSA_CONVERSATION_BACKEND: "scenario",
      VITE_NESSA_CONVERSATION_SCENARIO: "typo",
    },
  ])("rejects malformed selection %j", (source) => {
    expect(() => loadEnvironment(source, true)).toThrow()
  })
  it.each(["echo", "offline"])("composes %s without a socket", async (scenario) => {
    const dependencies = createDependencies({
      environment: loadEnvironment(
        {
          VITE_NESSA_STAGE: "ci",
          VITE_NESSA_CONVERSATION_BACKEND: "scenario",
          VITE_NESSA_CONVERSATION_SCENARIO: scenario,
        },
        true,
      ),
    })
    expect(dependencies.usesLocalSession).toBe(false)
    const result = await makeStore(dependencies).dispatch(
      sendDraft({ content: [{ type: "text", text: "hello" }] }),
    )
    expect(sendDraft.fulfilled.match(result)).toBe(scenario === "echo")
    expect(dependencies.session.get()).toBeNull()
  })
})

it("allows the sample workspace only in development builds of dev and ci", () => {
  expect(
    loadEnvironment({ VITE_NESSA_SAMPLE_WORKSPACE: "1" }, true).sampleWorkspace,
  ).toBe(true)
  expect(loadEnvironment({}, true).sampleWorkspace).toBe(false)
  expect(() => loadEnvironment({ VITE_NESSA_SAMPLE_WORKSPACE: "true" }, true)).toThrow(
    "VITE_NESSA_SAMPLE_WORKSPACE must be 1",
  )
  for (const stage of ["dev", "ci", "alpha", "prod"]) {
    expect(() =>
      loadEnvironment(
        { VITE_NESSA_STAGE: stage, VITE_NESSA_SAMPLE_WORKSPACE: "1" },
        false,
      ),
    ).toThrow("Sample workspace requires")
  }
  expect(() =>
    loadEnvironment({ VITE_NESSA_STAGE: "prod", VITE_NESSA_SAMPLE_WORKSPACE: "1" }, true),
  ).toThrow("Sample workspace requires")
})

it("enables mock agents only in dev and ci stages", () => {
  expect(loadEnvironment({ VITE_NESSA_STAGE: "dev" }).mockAgents).toBe(true)
  expect(loadEnvironment({ VITE_NESSA_STAGE: "ci" }).mockAgents).toBe(true)
  expect(loadEnvironment({ VITE_NESSA_STAGE: "alpha" }).mockAgents).toBe(false)
  expect(loadEnvironment({ VITE_NESSA_STAGE: "prod" }).mockAgents).toBe(false)
})
