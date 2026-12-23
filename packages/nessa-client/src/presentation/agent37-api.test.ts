import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../ports/rpc-error.js"
import { createAgent37Api } from "./agent37-api.js"
import { createCloudApi } from "./cloud-api.js"

const agent37Status = (answer: unknown) =>
  createAgent37Api({ request: async () => answer }).status()
const cloudChoice = (answer: unknown) =>
  createCloudApi({ request: async () => answer }).read()

describe("agent37 api", () => {
  it("reads only the statuses the gateway sends", async () => {
    expect(await agent37Status({ state: "locked" })).toEqual({ state: "locked" })
    expect(
      await agent37Status({ state: "connected", template: "nessa-runtime@1" }),
    ).toEqual({
      state: "connected",
      template: "nessa-runtime@1",
    })
    for (const bad of [
      { state: "connected" },
      { state: "disconnected", template: "x" },
      { state: "connected", template: "x", key: "sk_live_leak" },
      null,
    ])
      await expect(agent37Status(bad)).rejects.toThrow()
    expect(await cloudChoice({ cloud: "agent37" })).toEqual({ cloud: "agent37" })
    await expect(cloudChoice({ cloud: "elsewhere" })).rejects.toThrow()
  })

  it("sends the key once and reports a refusal by its code alone", async () => {
    const sent: [string, unknown][] = []
    const api = createAgent37Api({
      request: async (method: string, params: unknown) => {
        sent.push([method, params])
        if (method === "agent37.save")
          throw new NessaRpcError(
            "agent37_unavailable",
            "the key sk_live_secret was refused",
          )
        return { cloud: "agent37" }
      },
    } as never)
    const cloud = createCloudApi({
      request: async (method: string, params: unknown) => {
        sent.push([method, params])
        if ((params as { cloud?: string }).cloud === "boat")
          throw new NessaRpcError("cloud_not_configured", "Boat is not connected")
        return { cloud: "agent37" }
      },
    } as never)
    await expect(api.save({ key: "sk_live_secret" })).rejects.toMatchObject({
      name: "NessaAgent37Error",
      refusal: "agent37_unavailable",
      message: "Agent37 operation refused (agent37_unavailable)",
    })
    expect(await cloud.choose("agent37")).toEqual({ cloud: "agent37" })
    await expect(cloud.choose("boat")).rejects.toMatchObject({
      name: "NessaCloudError",
      refusal: "cloud_not_configured",
    })
    expect(sent).toEqual([
      ["agent37.save", { key: "sk_live_secret" }],
      ["cloud.choose", { cloud: "agent37" }],
      ["cloud.choose", { cloud: "boat" }],
    ])
  })

  it("validates cloud.boxes lifecycle responses and redacts errors to typed refusal codes", async () => {
    const sample = {
      boxId: "11111111-2222-3333-4444-555555555555",
      name: "Cloud Box",
      cloud: "agent37",
      machine: "vm-1",
      url: "wss://box.example.com/",
      state: "running",
      mayRun: true,
      extraMachines: [],
      lostItsLabel: false,
      onAnotherAccount: false,
      createdAtMs: 100,
      updatedAtMs: 200,
    }
    const listed = {
      complete: true,
      boxes: [sample],
      otherMachines: [{ cloud: "agent37", id: "vm-2" }],
      unread: ["boat"],
    }
    const seenOptions = new Map<string, unknown>()
    const seenParams = new Map<string, unknown>()
    const cloud = createCloudApi({
      request: async (method: string, params?: unknown, options?: unknown) => {
        seenOptions.set(method, options)
        seenParams.set(method, params)
        switch (method) {
          case "cloud.boxes.list":
            return listed
          case "cloud.boxes.create":
          case "cloud.boxes.ensure":
            return { cloudBox: sample, credential: "enroll-once" }
          case "cloud.boxes.wake":
            return {
              boxId: sample.boxId,
              url: "wss://rotated.example.com/",
            }
          case "cloud.boxes.sleep":
            throw new NessaRpcError("cloud_box_active_work", "active terminal pid=42")
          case "cloud.boxes.rename":
            return { cloudBox: { ...sample, name: "Prod Box" } }
          case "cloud.boxes.delete":
            return { boxId: sample.boxId, deleted: false }
          case "cloud.boxes.remove":
            return params
          default:
            throw new Error(`unexpected ${method}`)
        }
      },
    } as never)

    expect(await cloud.boxes.list()).toEqual(listed)
    expect(
      await cloud.boxes.create({
        boxId: sample.boxId,
        name: "Cloud Box",
        cloud: "agent37",
      }),
    ).toEqual({
      cloudBox: sample,
      credential: "enroll-once",
    })
    expect(await cloud.boxes.ensure("boat")).toEqual({
      cloudBox: sample,
      credential: "enroll-once",
    })
    expect(seenParams.get("cloud.boxes.ensure")).toEqual({ cloud: "boat" })
    expect(seenOptions.get("cloud.boxes.ensure")).toEqual({ atLeastMs: 240_000 })
    expect(await cloud.boxes.wake(sample.boxId)).toEqual({
      boxId: sample.boxId,
      url: "wss://rotated.example.com/",
    })
    await expect(cloud.boxes.sleep(sample.boxId)).rejects.toMatchObject({
      name: "NessaCloudBoxError",
      refusal: "cloud_box_active_work",
      message: "Cloud box refused (cloud_box_active_work)",
    })
    expect((await cloud.boxes.rename(sample.boxId, "Prod Box")).name).toBe("Prod Box")
    expect(await cloud.boxes.delete(sample.boxId)).toEqual({
      boxId: sample.boxId,
      deleted: false,
    })
    const taken = { requestId: "ask-1", boxId: sample.boxId }
    expect(await cloud.boxes.remove(taken)).toEqual(taken)
    expect(seenOptions.get("cloud.boxes.create")).toEqual({ atLeastMs: 240_000 })
    expect(seenOptions.get("cloud.boxes.wake")).toEqual({ atLeastMs: 150_000 })
    expect(seenOptions.get("cloud.boxes.sleep")).toEqual({ atLeastMs: 60_000 })
    expect(seenOptions.get("cloud.boxes.delete")).toEqual({ atLeastMs: 60_000 })
  })

  it("reads a box some project starts on as in use when it is deleted", async () => {
    const cloud = createCloudApi({
      request: async () => {
        throw new NessaRpcError("cloud_box_in_use", "in use", undefined, undefined, "no")
      },
    } as never)
    await expect(
      cloud.boxes.delete("11111111-2222-4333-8444-555555555555"),
    ).rejects.toMatchObject({
      name: "NessaCloudBoxError",
      refusal: "cloud_box_in_use",
      changedNothing: true,
    })
    await expect(cloud.boxes.ensure("boat")).rejects.toMatchObject({
      refusal: "cloud_box_in_use",
    })
  })
})
