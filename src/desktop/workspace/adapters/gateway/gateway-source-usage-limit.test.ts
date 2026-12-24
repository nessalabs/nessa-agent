// @vitest-environment jsdom
import { NessaRpcError } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import type { WorkspaceUpdate } from "../../application/ports"
import { deferred, fakeGateway, view } from "./fake-gateway"
import { gatewaySource, type GatewayClock } from "./gateway-source"

const clock: GatewayClock = { now: () => 1_000_000, after: () => () => {} }
const flush = async () => {
  for (let i = 0; i < 50; i++) await Promise.resolve()
}

async function ready(beforeFollow?: (gateway: ReturnType<typeof fakeGateway>) => void) {
  const gateway = fakeGateway()
  beforeFollow?.(gateway)
  gateway.views.set("a", view("a", { usageLimitAutoContinue: false }))
  gateway.views.set("b", view("b", { usageLimitAutoContinue: false }))
  const source = gatewaySource({ connect: async () => gateway.client, clock })
  const updates: WorkspaceUpdate[] = []
  source.subscribe((update) => updates.push(update))
  await source.transcript("a")
  await source.transcript("b")
  const preferences = () =>
    updates.flatMap((update) =>
      update.kind === "transcript"
        ? [[update.transcript.sessionId, update.transcript.usageLimitAutoContinue]]
        : [],
    )
  return { gateway, source, preferences }
}

describe("usage-limit preference publication", () => {
  it("keeps the command pending after the RPC until every open conversation has a fresh frame", async () => {
    const { gateway, source, preferences } = await ready()
    const frame = deferred()
    gateway.once("followView", async (normal) => {
      await frame.promise
      return normal()
    })
    let completed = false
    const command = source.setUsageLimitAutoContinue(true, "person").then(() => {
      completed = true
    })
    await flush()
    expect(gateway.count("setUsageLimitAutoContinue")).toBe(1)
    expect(completed).toBe(false)
    expect(preferences()).not.toContainEqual(["a", true])
    frame.resolve()
    await command
    expect(preferences()).toContainEqual(["a", true])
    expect(preferences()).toContainEqual(["b", true])
    expect(
      gateway.calls
        .filter((call) => call.method === "followView")
        .map((call) => call.args[0]),
    ).toEqual(["a", "b", "a", "b"])
    source.dispose()
  })

  it("accepts the fresh external winner instead of projecting the requested value", async () => {
    const { gateway, source, preferences } = await ready()
    gateway.once("setUsageLimitAutoContinue", async () => ({
      requestId: "receipt-before-external-change",
      enabled: true,
    }))
    await source.setUsageLimitAutoContinue(true, "person")
    expect(preferences()).not.toContainEqual(["a", true])
    expect((await source.transcript("a")).usageLimitAutoContinue).toBe(false)
    expect(gateway.count("followView")).toBe(4)
    source.dispose()
  })

  it("coalesces an earlier command's remaining waiters onto a newer refresh", async () => {
    const { gateway, source, preferences } = await ready()
    const oldFrame = deferred()
    gateway.once("followView", async (normal) => normal())
    gateway.once("followView", async (normal) => {
      await oldFrame.promise
      return normal()
    })
    let firstCompleted = false
    const first = source.setUsageLimitAutoContinue(true, "person").then(() => {
      firstCompleted = true
    })
    await flush()
    expect(preferences()).toContainEqual(["a", true])
    expect(firstCompleted).toBe(false)
    const second = source.setUsageLimitAutoContinue(false, "person")
    oldFrame.resolve()
    await Promise.all([first, second])
    expect((await source.transcript("a")).usageLimitAutoContinue).toBe(false)
    expect((await source.transcript("b")).usageLimitAutoContinue).toBe(false)
    source.dispose()
  })

  it("tells nothing the chat shows between the command and the frame asked for after it", async () => {
    const { gateway, source, preferences } = await ready()
    const fresh = deferred()
    gateway.once("followView", async (normal) => {
      await fresh.promise
      return normal()
    })
    let completed = false
    const command = source.setUsageLimitAutoContinue(true, "person").then(() => {
      completed = true
    })
    await flush()
    expect(gateway.live("a")).toBe(1)
    expect(preferences()).not.toContainEqual(["a", true])
    expect(completed).toBe(false)
    fresh.resolve()
    await command
    expect(preferences()).toContainEqual(["a", true])
    source.dispose()
  })

  it("[MODEL-080|test|selection-waiters] releases a rejected selection before the next preference refresh", async () => {
    const { source, preferences } = await ready()
    await expect(source.transcript("a", "fresh")).rejects.toMatchObject({
      reason: "unavailable",
    })
    await source.setUsageLimitAutoContinue(true, "person")
    expect(preferences()).toContainEqual(["a", true])
    source.dispose()
  })

  it("[MODEL-080|test|selection-waiters] keeps a pending selection requirement when a preference refresh supersedes it", async () => {
    const { gateway, source, preferences } = await ready()
    const oldFrame = deferred()
    gateway.once("followView", async (normal) => {
      await oldFrame.promise
      return normal()
    })
    const selection = source.transcript("a", "fresh")
    const selectionRefused = expect(selection).rejects.toMatchObject({
      reason: "unavailable",
    })
    await flush()
    expect(gateway.count("followView")).toBe(3)
    const preference = source.setUsageLimitAutoContinue(true, "person")
    const preferenceRefused = expect(preference).rejects.toMatchObject({
      reason: "unavailable",
    })
    await flush()
    oldFrame.resolve()
    await Promise.all([selectionRefused, preferenceRefused])
    expect(preferences()).not.toContainEqual(["a", true])
    expect(preferences()).toContainEqual(["b", true])
    source.dispose()
  })

  it("rejects a committed preference whose fresh subscription cannot be read", async () => {
    const { gateway, source } = await ready()
    gateway.once("followView", async () => {
      throw new NessaRpcError("storage_unavailable", "No frame")
    })
    await expect(source.setUsageLimitAutoContinue(true, "person")).rejects.toMatchObject({
      reason: "unavailable",
    })
    source.dispose()
  })

  it("rejects when disposed while its post-ACK frame is still pending", async () => {
    const { gateway, source } = await ready()
    const frame = deferred()
    gateway.once("followView", async (normal) => {
      await frame.promise
      return normal()
    })
    const command = source.setUsageLimitAutoContinue(true, "person")
    const rejected = expect(command).rejects.toMatchObject({ reason: "unavailable" })
    await flush()
    source.dispose()
    frame.resolve()
    await rejected
  })
})
