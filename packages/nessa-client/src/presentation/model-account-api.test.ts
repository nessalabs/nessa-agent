import { describe, expect, it } from "vitest"
import { NessaRpcError } from "../ports/rpc-error.js"
import { createModelAccountApi, modelAccountRefusal } from "./model-account-api.js"

function recording(reply: object) {
  const asked: unknown[] = []
  const api = createModelAccountApi({
    request: async (method: string, params: { requestId?: string }) => {
      asked.push([method, params])
      return params.requestId === undefined
        ? reply
        : { ...reply, requestId: params.requestId }
    },
  } as never)
  return { api, asked }
}

describe("model accounts", () => {
  it("reads one group's account", async () => {
    const view = {
      groupId: "grp_red",
      revision: 2,
      keys: ["anthropic"],
      fallsBackToOrganization: true,
    }
    const { api, asked } = recording(view)
    expect(await api.get("grp_red")).toEqual(view)
    expect(asked).toEqual([["modelAccount.get", { groupId: "grp_red" }]])
  })

  it("sends each change with its request id and the revision it was made from", async () => {
    const { api, asked } = recording({
      applied: true,
      revision: 3,
    })
    await api.setKey("key-1", 2, "grp_red", "anthropic", "sk-ant-x")
    await api.clearKey("key-2", 3, "grp_red", "openai")
    expect(asked).toEqual([
      [
        "modelAccount.setKey",
        {
          requestId: "key-1",
          revision: 2,
          groupId: "grp_red",
          provider: "anthropic",
          apiKey: "sk-ant-x",
        },
      ],
      [
        "modelAccount.clearKey",
        {
          requestId: "key-2",
          revision: 3,
          groupId: "grp_red",
          provider: "openai",
        },
      ],
    ])
  })

  it("rejects an answer that is not the declared shape", async () => {
    const { api } = recording({ groupId: "grp_red", revision: 1, keys: ["gemini"] })
    await expect(api.get("grp_red")).rejects.toThrow()
  })

  it("names a known refusal and nothing else", () => {
    expect(
      modelAccountRefusal(new NessaRpcError("model_key_rejected", "model_key_rejected")),
    ).toBe("model_key_rejected")
    expect(
      modelAccountRefusal(new NessaRpcError("forbidden", "forbidden")),
    ).toBeUndefined()
  })
})
