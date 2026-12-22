import { describe, expect, it, vi } from "vitest"
import protocol from "../../../../protocol/product/v1.json"
import { NessaRpcError } from "../application/rpc-error.js"
import { copiesBounds, createCopiesApi, NessaCopiesError } from "./copies-api.js"

const off = { state: "off", waiting: 0, copied: 0, onlyHere: 0, failed: 0 }
const computerId = "device_00000000000000000000000000000001"
const artifactId = "00000000000000000000000000000001"

describe("copies API", () => {
  it("sends each method with its own params", async () => {
    const answers: Record<string, object> = {
      "copies.status": off,
      "copies.computers": { computers: [] },
      "copies.list": { copies: [], unreadable: 0 },
      "copies.find": { copies: [{ artifactId, state: "copied" }] },
      "copies.read": { data: "b25l" },
    }
    const request = vi.fn(
      async (method: string) => answers[method] ?? { requestId: "one", status: off },
    )
    const api = createCopiesApi({ request })
    const read = { computerId, artifactId, version: 1, offset: 0 }
    await api.status()
    await api.set({ requestId: "one", on: true })
    await api.setArtifact({ requestId: "one", artifactId, copy: false })
    await api.computers()
    await api.computers("after-this")
    await api.list({ computerId, cursor: "after-this" })
    await api.find([artifactId])
    await api.read(read)
    expect(request.mock.calls).toEqual([
      ["copies.status", {}],
      ["copies.set", { requestId: "one", on: true }],
      ["copies.setArtifact", { requestId: "one", artifactId, copy: false }],
      ["copies.computers", {}],
      ["copies.computers", { cursor: "after-this" }],
      ["copies.list", { computerId, cursor: "after-this" }],
      ["copies.find", { artifactIds: [artifactId] }],
      ["copies.read", read],
    ])
  })

  it("takes how many artifacts are found at once from the protocol", () => {
    const { artifactIds } = protocol.$defs.CopiesFindParams.properties
    expect(copiesBounds.foundAtOnce).toBe(artifactIds.maxItems)
  })

  it("refuses an answer that is not a status", async () => {
    const api = createCopiesApi({ request: async () => ({ ...off, state: "lost" }) })
    await expect(api.status()).rejects.toThrow(NessaCopiesError)
    await expect(api.status()).rejects.toMatchObject({ isMalformed: true })
  })

  it("names the refusal and never the cause's own words", async () => {
    const refused = (code: string) =>
      createCopiesApi({
        request: async () => {
          throw new NessaRpcError(code, "a secret detail")
        },
      }).status()
    await expect(refused("copies_storage_unavailable")).rejects.toMatchObject({
      refusal: "copies_storage_unavailable",
      message: "Copies refused (copies_storage_unavailable)",
    })
    await expect(refused("something_else")).rejects.toMatchObject({
      refusal: undefined,
      isMalformed: false,
      message: "Copies unavailable",
    })
  })
})
