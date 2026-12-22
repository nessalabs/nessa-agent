import { describe, expect, it, vi } from "vitest"
import { NessaSessionUnavailableError } from "../application/managed-session.js"
import { NessaRpcError } from "../application/rpc-error.js"
import { PageErrorCode } from "../generated/product.js"
import { createPagesApi, pageBounds, PAGE_FILES_TIMEOUT_MS } from "./pages-api.js"

const pageId = `page_${"0".repeat(32)}`
const artifactId = "1".repeat(32)
const requestId = "press-1"

const failing = (cause: unknown) =>
  createPagesApi({ request: async () => Promise.reject(cause) }).find({ artifactId })

describe("Nessa pages API", () => {
  it("sends each ask as it was given and gives a publish time to carry its files", async () => {
    const request = vi.fn(async (method: string) =>
      method === "page.delete" ? { requestId, pageId } : { artifactId, pages: [] },
    )
    const pages = createPagesApi({ request })
    await pages.find({ artifactId }).catch(() => undefined)
    await pages.delete({ requestId, pageId, expectedChange: 3 })
    await pages.publish({ requestId, artifactId, version: 2 }).catch(() => undefined)
    expect(request.mock.calls).toEqual([
      ["page.find", { artifactId }],
      ["page.delete", { requestId, pageId, expectedChange: 3 }],
      [
        "page.publish",
        { requestId, artifactId, version: 2 },
        { atLeastMs: PAGE_FILES_TIMEOUT_MS },
      ],
    ])
  })

  it("keeps a refusal apart from a call that was not sent, was lost or cannot be read", async () => {
    for (const refusal of Object.values(PageErrorCode))
      await expect(failing(new NessaRpcError(refusal, "No."))).rejects.toMatchObject({
        refusal,
        failure: "refused",
      })
    for (const code of ["forbidden", "unknown_method", "temporarily_unavailable"])
      await expect(failing(new NessaRpcError(code, "No."))).rejects.toMatchObject({
        code,
        refusal: undefined,
        failure: "refused",
      })
    await expect(failing(new NessaRpcError("internal", "No."))).rejects.toMatchObject({
      failure: "lost",
    })
    await expect(failing(new NessaSessionUnavailableError())).rejects.toMatchObject({
      refusal: undefined,
      failure: "not_sent",
    })
    await expect(failing(new Error("closed"))).rejects.toMatchObject({ failure: "lost" })
    const broken = createPagesApi({ request: async () => ({ page: 1 }) })
    await expect(broken.read({ pageId })).rejects.toMatchObject({ failure: "malformed" })
  })

  it("takes the longest name from the schema", () => {
    expect(pageBounds.nameCharacters).toBeGreaterThan(0)
  })
})
