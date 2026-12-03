import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createGroupApi, groupRefusal } from "./group-api.js"

const change = { revision: 8, groupId: "group-1" }

function recording(reply: unknown) {
  const asked: unknown[] = []
  const api = createGroupApi({
    request: async (method: string, params: unknown) => {
      asked.push([method, params])
      return reply
    },
  } as never)
  return { api, asked }
}

describe("groups", () => {
  it("lists the organization's groups", async () => {
    const list = {
      revision: 7,
      groups: [{ id: "group-root", parentId: null, name: "Everyone", memberCount: 0 }],
    }
    const { api, asked } = recording(list)
    expect(await api.list()).toEqual(list)
    expect(asked).toEqual([["group.list", {}]])
  })

  it("sends each change with the revision it was made from", async () => {
    const { api, asked } = recording(change)
    await api.create(7, "group-root", "Design")
    await api.rename(8, "group-1", "Research")
    await api.move(9, "group-1", "group-root")
    await api.addMember(10, "group-1", "membership-2")
    await api.removeMember(11, "group-1", "membership-2")
    await api.delete(12, "group-1")
    expect(asked).toEqual([
      ["group.create", { revision: 7, parentId: "group-root", name: "Design" }],
      ["group.rename", { revision: 8, groupId: "group-1", name: "Research" }],
      ["group.move", { revision: 9, groupId: "group-1", parentId: "group-root" }],
      [
        "group.addMember",
        { revision: 10, groupId: "group-1", membershipId: "membership-2" },
      ],
      [
        "group.removeMember",
        { revision: 11, groupId: "group-1", membershipId: "membership-2" },
      ],
      ["group.delete", { revision: 12, groupId: "group-1" }],
    ])
  })

  it("rejects an answer that is not the declared shape", async () => {
    const { api } = recording({ revision: 8 })
    await expect(api.create(7, "group-root", "Design")).rejects.toThrow()
  })

  it("names a known refusal and nothing else", () => {
    expect(
      groupRefusal(new NessaRpcError("revision_conflict", "revision_conflict")),
    ).toBe("revision_conflict")
    expect(groupRefusal(new NessaRpcError("forbidden", "forbidden"))).toBeUndefined()
    expect(groupRefusal(new Error("revision_conflict"))).toBeUndefined()
  })
})
