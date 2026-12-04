import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../application/rpc-error.js"
import { createPeopleApi, personRefusal } from "./people-api.js"

describe("people", () => {
  it("renames a person at the revision it was read from", async () => {
    const asked: unknown[] = []
    const api = createPeopleApi({
      request: async (method: string, params: unknown) => {
        asked.push([method, params])
        return { revision: 9 }
      },
    } as never)
    expect(await api.rename(8, "person-1", "Ada Lovelace")).toEqual({ revision: 9 })
    expect(asked).toEqual([
      [
        "person.rename",
        { revision: 8, principalId: "person-1", displayName: "Ada Lovelace" },
      ],
    ])
  })

  it("names the refusals this build knows", () => {
    expect(personRefusal(new NessaRpcError("revision_conflict", "moved"))).toBe(
      "revision_conflict",
    )
    expect(personRefusal(new NessaRpcError("something_else", "no"))).toBeUndefined()
    expect(personRefusal(new Error("no"))).toBeUndefined()
  })
})
