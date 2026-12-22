import { describe, expect, it, vi } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createLibraryApi, NessaLibraryError } from "./library-api.js"

const artifactId = "00000000000000000000000000000001"
const folderId = "00000000000000000000000000000002"
const requestId = "one"
const place = { folderId }
const folder = { folderId, name: "Trips", place: {}, change: 1 }
const placement = { requestId, artifactId, name: "plan.md", place, change: 2 }

describe("library API", () => {
  it("sends each method with its own params", async () => {
    const answers: Record<string, object> = {
      "folder.list": { folders: [{ ...folder, reach: "own" }] },
      "folder.delete": { requestId, applied: true },
      "artifact.create": placement,
      "artifact.rename": placement,
      "artifact.move": placement,
    }
    const request = vi.fn(
      async (method: string) => answers[method] ?? { requestId, folder },
    )
    const api = createLibraryApi({ request })
    const calls = [
      [api.folders, "folder.list", { cursor: "50" }],
      [api.createFolder, "folder.create", { requestId, name: "Trips", place: {} }],
      [
        api.renameFolder,
        "folder.rename",
        { requestId, folderId, expectedName: "seen", name: "Trips" },
      ],
      [api.moveFolder, "folder.move", { requestId, folderId, place: {} }],
      [api.deleteFolder, "folder.delete", { requestId, folderId }],
      [api.createArtifact, "artifact.create", { requestId, name: "plan.md", place }],
      [
        api.renameArtifact,
        "artifact.rename",
        { requestId, artifactId, expectedName: "seen", name: "plan.md" },
      ],
      [api.moveArtifact, "artifact.move", { requestId, artifactId, place }],
    ] as const
    for (const [call, , params] of calls) await call(params as never)
    expect(request.mock.calls).toEqual(
      calls.map(([, method, params]) => [method, params]),
    )
  })

  it("refuses an answer that is not a list of folders", async () => {
    const api = createLibraryApi({ request: async () => ({ folders: [{ folderId }] }) })
    await expect(api.folders({})).rejects.toThrow(NessaLibraryError)
    await expect(api.folders({})).rejects.toMatchObject({ isMalformed: true })
  })

  it("names the refusal and never the cause's own words", async () => {
    const refused = (code: string) =>
      createLibraryApi({
        request: async () => {
          throw new NessaRpcError(code, "a secret detail")
        },
      }).folders({})
    await expect(refused("folder_not_found")).rejects.toMatchObject({
      refusal: "folder_not_found",
      message: "Library refused (folder_not_found)",
    })
    await expect(refused("something_else")).rejects.toMatchObject({
      refusal: undefined,
      isMalformed: false,
      message: "Library unavailable",
    })
  })
})
