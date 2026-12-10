// @vitest-environment jsdom
/** Native setting receipts and independent source frames remain separate. */
import { describe, expect, it } from "vitest"
import { NessaConversationControlError, NessaRpcError } from "@nessa/client"
import { fakeGateway, row, view } from "./fake-gateway"
import { gatewaySource, type GatewayClock } from "./gateway-source"
import type { WorkspaceUpdate } from "../../application/ports"
import { fixtureListing } from "../in-memory/fixture-catalog"

const old = "claude-opus-5"
const next = { provider: "anthropic", modelId: "claude-sonnet-5" }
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

describe("same-provider gateway control", () => {
  it("preserves request identity and reads for recovery without publishing an ACK as a frame", async () => {
    const { gateway, source, updates } = await ready()
    gateway.once("setModel", () =>
      Promise.resolve({
        requestId: "original-request",
        model: next.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      }),
    )
    const before = updates.length
    const result = await source.setModel("a", next, "original-request", "person")
    expect(result).toMatchObject({
      requestId: "original-request",
      model: next.modelId,
      effect: "nextTurn",
    })
    expect(gateway.calls.filter((call) => call.method === "setModel")).toEqual([
      {
        method: "setModel",
        args: ["a", next.modelId, { requestId: "original-request" }],
      },
    ])
    expect(gateway.count("read")).toBe(2)
    expect(
      updates.slice(before).filter((update) => update.kind === "transcript"),
    ).toEqual([])
    gateway.publish("a")
    for (let i = 0; i < 20; i++) await Promise.resolve()
    expect((await source.transcript("a")).sessionId).toBe("a")
    source.dispose()
  })

  it("carries the conversation on under another provider's agent, never a native setting", async () => {
    const { gateway, source } = await ready()
    const astra = { provider: "openai", modelId: "gpt-6-astra" }
    const result = await source.setModel("a", astra, "switch", "person")
    expect(result).toMatchObject({ requestId: "switch", model: astra.modelId })
    expect(gateway.count("setModel")).toBe(0)
    expect(gateway.calls.filter((call) => call.method === "switchAgent")).toEqual([
      {
        method: "switchAgent",
        args: ["a", "codex", astra.modelId, { requestId: "switch" }],
      },
    ])
    // The view read after it lists the switch, and the transcript draws it.
    const transcript = await source.transcript("a")
    expect(transcript.messages.at(-1)).toMatchObject({
      role: "handoff",
      handoff: { kind: "switch", to: { agent: "codex", model: astra.modelId } },
    })
    source.dispose()
  })

  it("asks nothing for the model the settled conversation already runs", async () => {
    const { gateway, source } = await ready()
    const result = await source.setModel(
      "a",
      { provider: "anthropic", modelId: old },
      "again",
      "person",
    )
    expect(result).toMatchObject({
      requestId: "again",
      model: old,
      approvalMode: "ask",
      sourceReconciled: true,
    })
    expect(gateway.count("setModel")).toBe(0)
    expect(gateway.count("switchAgent")).toBe(0)
    source.dispose()
  })

  it("refuses a switch the gateway did not make, and a provider no agent runs", async () => {
    const { gateway, source } = await ready()
    gateway.once("switchAgent", () =>
      Promise.resolve({ requestId: "switch", applied: false }),
    )
    await expect(
      source.setModel(
        "a",
        { provider: "openai", modelId: "gpt-6-astra" },
        "switch",
        "person",
      ),
    ).rejects.toMatchObject({
      reason: "not-supported",
      uncertain: false,
      diagnostic: { code: "model_change_not_applied" },
    })
    await expect(
      source.setModel("a", { provider: "nobody", modelId: "m" }, "other", "person"),
    ).rejects.toMatchObject({ reason: "not-supported" })
    expect(gateway.count("switchAgent")).toBe(1)
    expect(gateway.count("setModel")).toBe(0)
    source.dispose()
  })

  it("keeps the primary typed not-applied refusal and does not retry the native operation", async () => {
    const { gateway, source } = await ready()
    gateway.once("setModel", () =>
      Promise.reject(
        new NessaConversationControlError(
          "a",
          "request",
          undefined,
          new NessaRpcError("model_change_not_applied", "not parsed"),
        ),
      ),
    )
    await expect(source.setModel("a", next, "request", "person")).rejects.toMatchObject({
      diagnostic: { code: "model_change_not_applied" },
    })
    expect(gateway.count("setModel")).toBe(1)
    expect(gateway.count("read")).toBe(2)
    source.dispose()
  })

  it("does not dispatch a native setting when the preceding reconciliation read fails", async () => {
    const { gateway, source } = await ready()
    gateway.once("read", () =>
      Promise.reject(new NessaRpcError("conversation_not_found", "not parsed")),
    )
    await expect(source.setModel("a", next, "request", "person")).rejects.toBeDefined()
    expect(gateway.count("setModel")).toBe(0)
    source.dispose()
  })
  it("does not dispatch a native setting without a fresh applied source frame", async () => {
    const { gateway, source } = await ready()
    gateway.once("subscribe", () =>
      Promise.reject(new NessaRpcError("unavailable", "no frame")),
    )
    await expect(source.setModel("a", next, "request", "person")).rejects.toBeDefined()
    expect(gateway.count("setModel")).toBe(0)
    source.dispose()
  })
  it("preserves an uncertain control when its final reconciliation read also fails", async () => {
    const { gateway, source } = await ready()
    gateway.once("setModel", () => {
      gateway.once("read", () =>
        Promise.reject(new NessaRpcError("unavailable", "read unavailable")),
      )
      return Promise.reject(
        new NessaConversationControlError(
          "a",
          "request",
          undefined,
          new NessaRpcError("model_change_uncertain", "not parsed"),
        ),
      )
    })
    await expect(source.setModel("a", next, "request", "person")).rejects.toMatchObject({
      uncertain: true,
      diagnostic: { code: "model_change_uncertain" },
    })
    expect(gateway.count("setModel")).toBe(1)
    source.dispose()
  })
  it.each(["changing", "recovery_required"] as const)(
    "does not ask native while authoritative reconciliation retains %s",
    async (status) => {
      const { gateway, source } = await ready()
      gateway.views.set(
        "a",
        view("a", {
          runtime,
          modelChange: {
            requestId: "prior",
            requestedModel: next.modelId,
            status,
          },
        }),
      )
      await expect(source.setModel("a", next, "request", "person")).rejects.toMatchObject(
        {
          uncertain: true,
        },
      )
      expect(gateway.count("setModel")).toBe(0)
      source.dispose()
    },
  )
  it("reports a reconciled receipt only after the fresh source frame, including a newer controller model", async () => {
    const { gateway, source } = await ready()
    const other = "claude-fable-5-1"
    gateway.once("setModel", () => {
      gateway.views.set(
        "a",
        view("a", { model: other, runtime: { ...runtime, model: other } }),
      )
      return Promise.resolve({
        requestId: "request",
        model: next.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      })
    })
    await expect(source.setModel("a", next, "request", "person")).resolves.toMatchObject({
      model: next.modelId,
      sourceReconciled: true,
    })
    expect(
      (await source.index()).sessions.find((session) => session.id === "a")?.model
        .modelId,
    ).toBe(other)
    expect(gateway.count("read")).toBe(2)
    source.dispose()
  })
  it("does not call a receipt reconciled when its fresh source read fails", async () => {
    const { gateway, source } = await ready()
    gateway.once("setModel", () => {
      gateway.once("read", () =>
        Promise.reject(new NessaRpcError("unavailable", "read unavailable")),
      )
      return Promise.resolve({
        requestId: "request",
        model: next.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      })
    })
    await expect(source.setModel("a", next, "request", "person")).resolves.toMatchObject({
      sourceReconciled: false,
    })
    source.dispose()
  })
  it("does not call a fresh frame reconciled when it has no known model", async () => {
    const { gateway, source } = await ready()
    gateway.once("setModel", () => {
      gateway.views.set("a", view("a", { runtime: undefined }))
      return Promise.resolve({
        requestId: "request",
        model: next.modelId,
        approvalMode: "ask",
        effect: "nextTurn",
      })
    })
    await expect(source.setModel("a", next, "request", "person")).resolves.toMatchObject({
      sourceReconciled: false,
    })
    source.dispose()
  })
  it("keeps recovery required when the current source model is unknown and no agent is open, before any native control", async () => {
    const { gateway, source } = await ready()
    gateway.views.set(
      "a",
      view("a", { model: "not-in-the-catalogue", runtime: undefined }),
    )
    gateway.publish("a")
    for (let i = 0; i < 20; i++) await Promise.resolve()
    await expect(source.setModel("a", next, "request", "person")).rejects.toMatchObject({
      reason: "unavailable",
      uncertain: true,
    })
    expect(gateway.count("setModel")).toBe(0)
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
    await expect(source.setModel("a", next, "request", "person")).resolves.toMatchObject({
      model: next.modelId,
    })
    expect(gateway.count("setModel")).toBe(1)
    source.dispose()
  })
  it("does not send a model change when the view names no model and no agent is open", async () => {
    const { gateway, source } = await ready()
    gateway.views.set("a", view("a", { runtime: undefined, model: "" }))
    gateway.publish("a")
    for (let i = 0; i < 20; i++) await Promise.resolve()
    await expect(source.setModel("a", next, "request", "person")).rejects.toMatchObject({
      reason: "not-supported",
      uncertain: false,
      diagnostic: { code: "conversation_configuration_changed" },
    })
    expect(gateway.count("setModel")).toBe(0)
    source.dispose()
  })
  it("sends a model change for the conversation's model when no agent is open", async () => {
    const { gateway, source } = await ready()
    gateway.views.set("a", view("a", { runtime: undefined, model: old }))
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
    await expect(source.setModel("a", next, "request", "person")).resolves.toMatchObject({
      model: next.modelId,
    })
    expect(gateway.count("setModel")).toBe(1)
    source.dispose()
  })
})
