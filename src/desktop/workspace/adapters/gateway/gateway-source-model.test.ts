// @vitest-environment jsdom
/** Native setting receipts and independent source frames remain separate. */
import { describe, expect, it } from "vitest"
import { NessaRpcError } from "@nessa/client/internal"
import { fakeGateway, row, view } from "./fake-gateway"
import { gatewaySource, type GatewayClock } from "./gateway-source"
import type { WorkspaceUpdate } from "../../application/ports"
import { fixtureListing } from "../in-memory/fixture-catalog"

const old = "claude-opus-5"
const next = { agent: "claude", modelId: "claude-sonnet-5" }
const runtime = {
  model: old,
  provider: "test",
  workspace: "/",
  agent: "claude",
  modelName: "test",
  contextWindowTokens: 1,
  reasoning: false,
}
const clock: GatewayClock = { now: () => 1_000_000, after: () => () => {} }
async function ready() {
  const gateway = fakeGateway()
  gateway.agentsCatalog = fixtureListing
  gateway.rows.set("a", row("a"))
  gateway.views.set("a", view("a", { model: old, runtime }))
  const source = gatewaySource({
    connect: async () => gateway.client,
    clock,
    timing: { callMs: 5000, workspaceCallMs: 20000, retryMs: 1000 },
  })
  const updates: WorkspaceUpdate[] = []
  source.subscribe((update) => updates.push(update))
  await source.index()
  await source.transcript("a")
  return { gateway, source, updates }
}

describe("gateway selection requests", () => {
  const attempt = { requestId: "request", method: "setModel" } as const
  const switching = { requestId: "switch", method: "switchAgent" } as const
  const astra = { agent: "codex", modelId: "gpt-6-astra" }

  it.each([old, next.modelId])(
    "sends one correlated request even if a local frame shows %s",
    async (modelId) => {
      const { gateway, source, updates } = await ready()
      const before = updates.length
      const count = gateway.count("followView")
      const receipt = await source.setModel("a", { ...next, modelId }, attempt, "person")
      expect(receipt).toEqual({
        requestId: "request",
        model: modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      })
      expect(gateway.calls.filter((call) => call.method === "setModel")).toEqual([
        {
          method: "setModel",
          args: ["a", modelId, { requestId: "request", agent: "claude" }],
        },
      ])
      expect(gateway.count("followView")).toBe(count)
      expect(gateway.count("read")).toBe(0)
      expect(
        updates.slice(before).filter((update) => update.kind === "transcript"),
      ).toEqual([])
      source.dispose()
    },
  )

  it("uses the switch receipt's mode and the original method even after the source moves", async () => {
    const { gateway, source } = await ready()
    gateway.views.set(
      "a",
      view("a", {
        model: astra.modelId,
        runtime: { ...runtime, agent: "codex", model: astra.modelId },
        approvalMode: "full",
      }),
    )
    gateway.publish("a")
    gateway.once("switchAgent", () =>
      Promise.resolve({ requestId: "switch", applied: true, approvalMode: "ask" }),
    )
    await expect(source.setModel("a", astra, switching, "person")).resolves.toEqual({
      requestId: "switch",
      model: astra.modelId,
      approvalMode: "ask",
      effect: "nextTurn",
    })
    expect(gateway.calls.filter((call) => call.method === "switchAgent")).toEqual([
      {
        method: "switchAgent",
        args: ["a", "codex", astra.modelId, { requestId: "switch" }],
      },
    ])
    expect(gateway.count("setModel")).toBe(0)
    expect(gateway.count("read")).toBe(0)
    source.dispose()
  })

  it("reports a switch that was not applied as terminal", async () => {
    const { gateway, source } = await ready()
    gateway.once("switchAgent", () =>
      Promise.resolve({ requestId: "switch", applied: false }),
    )
    await expect(source.setModel("a", astra, switching, "person")).rejects.toMatchObject({
      uncertain: false,
      diagnostic: { code: "model_change_not_applied" },
    })
    source.dispose()
  })

  it.each([
    ["model_change_not_applied", false],
    ["selection_changed", false],
    ["turn_running", false],
    ["model_change_uncertain", true],
    ["approval_mode_uncertain", true],
  ] as const)(
    "keeps the gateway answer %s without a reconciliation read",
    async (code, uncertain) => {
      const { gateway, source } = await ready()
      gateway.once("setModel", () =>
        Promise.reject(
          new NessaRpcError(
            code,
            "not parsed",
            undefined,
            undefined,
            uncertain ? "unknown" : "no",
          ),
        ),
      )
      await expect(source.setModel("a", next, attempt, "person")).rejects.toMatchObject({
        uncertain,
        diagnostic: { code },
      })
      expect(gateway.count("setModel")).toBe(1)
      expect(gateway.count("read")).toBe(0)
      source.dispose()
    },
  )

  it("[MODEL-034|test|window-reads-view-agent] moves a closed chat off a model the gateway stopped listing", async () => {
    const { gateway, source } = await ready()
    gateway.views.set("a", view("a", { agent: "codex", model: "no-longer-offered" }))
    gateway.publish("a")
    for (let i = 0; i < 20; i++) await Promise.resolve()
    expect(await source.transcript("a")).toMatchObject({
      agent: "codex",
      model: { provider: "openai", modelId: "no-longer-offered" },
    })
    gateway.once("setModel", () =>
      Promise.resolve({
        requestId: "request",
        model: astra.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      }),
    )
    await expect(source.setModel("a", astra, attempt, "person")).resolves.toMatchObject({
      model: astra.modelId,
    })
    expect(gateway.count("setModel")).toBe(1)
    expect(gateway.count("switchAgent")).toBe(0)
    source.dispose()
  })

  it("CATALOG-020: moves a chat off a model the gateway stopped listing, by its open agent", async () => {
    const { gateway, source } = await ready()
    gateway.views.set(
      "a",
      view("a", {
        model: "not-in-the-catalogue",
        runtime: { ...runtime, model: "not-in-the-catalogue" },
      }),
    )
    gateway.publish("a")
    for (let i = 0; i < 20; i++) await Promise.resolve()
    gateway.once("setModel", () =>
      Promise.resolve({
        requestId: "request",
        model: next.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      }),
    )
    await expect(source.setModel("a", next, attempt, "person")).resolves.toMatchObject({
      model: next.modelId,
    })
    expect(gateway.count("setModel")).toBe(1)
    source.dispose()
  })
})
