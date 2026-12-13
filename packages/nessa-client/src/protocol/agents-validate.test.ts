import { describe, expect, it } from "vitest"

import { agentsList, agentsRuntimeStatus, runtimeRequestId } from "./agents-validate.js"
import { checkedShape } from "./product-shape.js"

describe("runtime request ID", () => {
  it.each(["\uD800", "\uDC00", "valid\uD800", "\uDC00valid"])(
    "rejects an unpaired UTF-16 surrogate before encoding",
    (requestId) => {
      expect(() => runtimeRequestId(requestId)).toThrow("Invalid runtime request ID")
    },
  )

  it("preserves a valid surrogate pair", () => {
    expect(runtimeRequestId("\uD83D\uDCA9")).toBe("\uD83D\uDCA9")
  })
})

describe("the agent catalog", () => {
  it("names its agents and hooks switches, and no other place to run", () => {
    const catalog = {
      agents: [
        {
          agent: "claude",
          launchSource: "default",
          defaultModel: "claude-sonnet-5",
          models: [
            {
              modelId: "claude-sonnet-5",
              displayName: "Claude Sonnet 5",
              maxContextWindowTokens: 200000,
              reasoning: true,
              imageInput: true,
              effortLevels: [],
              fastMode: false,
              approvalModes: [{ id: "ask", name: "Ask", description: "Ask first." }],
            },
          ],
        },
      ],
      defaultAgent: "claude",
      nativeHooks: { claude: "off", codex: "off" },
      launchSources: [],
      runtimes: [],
      catalog: { revision: 1, source: "baseline", overrideState: "none" },
      snapshotId: 1,
      gatewayEpoch: "0123456789abcdef0123456789abcdef",
    }
    expect(agentsList(catalog)).toEqual(catalog)
    expect(() => agentsList({ ...catalog, defaultAgent: "codex" })).toThrow(
      "Default agent is not configured",
    )
    // Every gateway runs only its own agents (ADR 1417): an older gateway's
    // places are not a catalog this client reads.
    expect(() =>
      agentsList(
        checkedShape(
          "AgentsListResult",
          { ...catalog, environments: [], commandHosts: [] },
          "AgentsListResult",
        ),
      ),
    ).toThrow()
  })
})

describe("runtime status notes", () => {
  const answer = (notes: unknown) => ({
    agents: [
      {
        agent: "claude",
        state: "ready",
        provisional: false,
        pinned: false,
        generation: 1,
        notes,
      },
    ],
    snapshotId: "s",
    gatewayEpoch: "e",
  })

  it("HOSTRT-030: keeps known notes and refuses an unknown kind, no names or too many", () => {
    const notes = [
      { kind: "provider_credentials_in_shell", names: ["AWS_ACCESS_KEY_ID"] },
    ]
    expect(agentsRuntimeStatus(answer(notes)).agents[0]?.notes).toEqual(notes)
    expect(() =>
      agentsRuntimeStatus(answer([{ kind: "later_kind", names: ["A"] }])),
    ).toThrow()
    expect(() =>
      agentsRuntimeStatus(
        answer([{ kind: "provider_credentials_in_shell", names: Array(9).fill("A") }]),
      ),
    ).toThrow()
    expect(() =>
      agentsRuntimeStatus(answer([{ kind: "provider_credentials_in_shell", names: [] }])),
    ).toThrow()
  })
})
