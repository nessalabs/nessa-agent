import { NessaRpcError } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { artifactIn } from "../../model/artifacts"
import { outputsGateway, type OutputsClient } from "./outputs-gateway"

const chat = "00000000-0000-4000-8000-000000000001"
const artifactId = "0123456789abcdef0123456789abcdef"

function gateway(answers: { delete?: string; unlink?: string }) {
  const asked: unknown[] = []
  const answering = (method: "delete" | "unlink") => (params: object) => {
    asked.push([method, params])
    const code = answers[method]
    return code === undefined
      ? Promise.resolve({ applied: true })
      : Promise.reject(new NessaRpcError(code, "no"))
  }
  let ids = 0
  const outputs = outputsGateway({
    local: async () =>
      ({
        artifacts: { delete: answering("delete"), unlink: answering("unlink") },
      }) as unknown as OutputsClient,
    newId: () => `r${++ids}`,
  })
  return { outputs, asked }
}

const inChat = artifactIn(chat, artifactId)

describe("deleting an artifact", () => {
  it("deletes it by its own id, in a chat or in none", async () => {
    for (const key of [inChat, { gatewayId: "local", artifactId }]) {
      const { outputs, asked } = gateway({})
      await outputs.delete(key)
      expect(asked).toEqual([["delete", { requestId: "r1", artifactId }]])
    }
  })

  it("takes someone else's artifact out of the chat instead", async () => {
    const { outputs, asked } = gateway({ delete: "artifact_not_found" })
    await outputs.delete(inChat)
    expect(asked.at(-1)).toEqual([
      "unlink",
      { requestId: "r2", artifactId, conversationId: chat },
    ])
  })

  it("counts an artifact another window already deleted as deleted", async () => {
    const gone = { delete: "artifact_not_found", unlink: "artifact_not_found" }
    await expect(gateway(gone).outputs.delete(inChat)).resolves.toBeUndefined()
  })

  it("passes on any other refusal", async () => {
    for (const answers of [
      { delete: "library_storage_unavailable" },
      { delete: "artifact_not_found", unlink: "conversation_not_found" },
    ])
      await expect(gateway(answers).outputs.delete(inChat)).rejects.toBeInstanceOf(
        NessaRpcError,
      )
  })
})
