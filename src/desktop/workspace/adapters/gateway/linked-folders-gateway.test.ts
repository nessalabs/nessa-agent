import { Refusal } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import type { LinkedFolderFailure } from "../../application/ports"
import { linkedFoldersGateway } from "./linked-folders-gateway"

function setUp() {
  const sharing = {
    listLinkedFolders: vi.fn(async () => ({ items: [{ path: "/a" }, { path: "/b" }] })),
    addLinkedFolder: vi.fn(async ({ path }: { path: string }) => ({ path })),
    removeLinkedFolder: vi.fn(async () => ({})),
    answerFolderAsk: vi.fn(async () => ({})),
  }
  const folders = linkedFoldersGateway({
    connected: async () =>
      ({ sharing }) as unknown as Awaited<
        ReturnType<Parameters<typeof linkedFoldersGateway>[0]["connected"]>
      >,
  })
  return { sharing, folders }
}

describe("FOLDERLINK-008: linked folders of a project", () => {
  it("lists, links and unlinks by the project's id", async () => {
    const { sharing, folders } = setUp()
    expect(await folders.list("p1")).toEqual(["/a", "/b"])
    await folders.link("p1", "/c")
    await folders.unlink("p1", "/a")
    expect(sharing.listLinkedFolders).toHaveBeenCalledWith({ projectId: "p1" })
    expect(sharing.addLinkedFolder).toHaveBeenCalledWith({ projectId: "p1", path: "/c" })
    expect(sharing.removeLinkedFolder).toHaveBeenCalledWith({
      projectId: "p1",
      path: "/a",
    })
  })

  it("hands the person's answer over", async () => {
    const { sharing, folders } = setUp()
    await folders.answer("ask-1", false)
    expect(sharing.answerFolderAsk).toHaveBeenCalledWith({ askId: "ask-1", allow: false })
  })

  it.each<[string, LinkedFolderFailure]>([
    ["folder_ask_gone", "gone"],
    ["too_many_folders", "too-many"],
    ["not_a_folder", "not-a-folder"],
    ["path_not_found", "not-found"],
    ["folder_not_supported", "not-supported"],
    ["not_allowed", "not-allowed"],
    ["unavailable", "unavailable"],
    ["something_new", "unavailable"],
  ])("says %s as %s", async (code, failure) => {
    const { sharing, folders } = setUp()
    sharing.addLinkedFolder.mockRejectedValue(
      new Refusal("linkedFolders.add", code, "no", { message: "no", listed: true }),
    )
    await expect(folders.link("p1", "/c")).rejects.toMatchObject({ failure })
  })
})
