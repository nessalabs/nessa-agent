import { describe, expect, it } from "vitest"
import { answeringClient, refusing } from "@nessa/client/testing"
import { nativeHooksGateway } from "./native-hooks-gateway"

describe("nativeHooksGateway", () => {
  it("reads the stored choice even when Claude is not in the catalog", async () => {
    const { calls } = answeringClient({
      "agents.list": () => ({
        defaultAgent: "opencode",
        nativeHooks: { claude: "on", codex: "off" },
        catalog: { revision: 1, source: "baseline", overrideState: "none" },
        snapshotId: 1,
        gatewayEpoch: "0123456789abcdef0123456789abcdef",
        launchSources: [],
        runtimes: [],
        items: [
          {
            agent: "opencode",
            defaultModel: "m",
            launchSource: "default",
            models: [
              {
                modelId: "m",
                displayName: "M",
                maxContextWindowTokens: 1,
                reasoning: false,
                imageInput: false,
                effortLevels: [],
                startLevels: [],
                fastMode: false,
                approvalModes: [{ id: "ask", name: "Ask", description: "Asks first" }],
              },
            ],
          },
        ],
      }),
    })
    const gateway = nativeHooksGateway({ connected: async () => calls })
    await expect(gateway.read()).resolves.toEqual({
      ok: true,
      choice: {
        claude: true,
        codex: false,
      },
      unconfigured: ["claude", "codex"],
    })
  })

  it("sends the harness and reports a refusal without a new choice", async () => {
    const { calls, asked } = answeringClient({
      "agents.list": () => {
        throw refusing("internal_error")
      },
      "agents.setNativeHooks": ({ requestId, agent }) => ({
        requestId,
        agent,
        enabled: false,
      }),
    })
    const gateway = nativeHooksGateway({ connected: async () => calls })
    await expect(gateway.read()).resolves.toEqual({ ok: false })
    await expect(gateway.set("codex", true, "attempt")).resolves.toEqual({
      ok: true,
      agent: "codex",
      enabled: false,
    })
    expect(asked.at(-1)?.params).toEqual({
      agent: "codex",
      enabled: true,
      requestId: "attempt",
    })
  })
})
