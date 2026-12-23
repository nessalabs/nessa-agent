import { answeringClient, refusing } from "@nessa/client/testing"
import { describe, expect, it } from "vitest"
import { artifactIn } from "../../model/artifacts"
import { outputsGateway } from "./outputs-gateway"

const chat = "00000000-0000-4000-8000-000000000001"
const artifactId = "0123456789abcdef0123456789abcdef"

function gateway(refused: { delete?: string; unlink?: string }) {
  const answering = (code: string | undefined) => (params: { requestId: string }) => {
    if (code !== undefined) throw refusing(code)
    return { applied: true, requestId: params.requestId }
  }
  const { calls, asked } = answeringClient({
    "artifact.delete": answering(refused.delete),
    "artifact.unlink": answering(refused.unlink),
  })
  let ids = 0
  const outputs = outputsGateway({
    connected: async () => calls,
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
      expect(asked).toEqual([
        { method: "artifact.delete", params: { requestId: "r1", artifactId } },
      ])
    }
  })

  it("takes someone else's artifact out of the chat instead", async () => {
    const { outputs, asked } = gateway({ delete: "artifact_not_found" })
    await outputs.delete(inChat)
    expect(asked.at(-1)).toEqual({
      method: "artifact.unlink",
      params: { requestId: "r2", artifactId, conversationId: chat },
    })
  })

  it("counts an artifact another window already deleted as deleted", async () => {
    const gone = { delete: "artifact_not_found", unlink: "artifact_not_found" }
    await expect(gateway(gone).outputs.delete(inChat)).resolves.toBeUndefined()
  })

  it("passes on any other refusal", async () => {
    for (const [code, answers] of [
      ["library_storage_unavailable", { delete: "library_storage_unavailable" }],
      [
        "conversation_not_found",
        { delete: "artifact_not_found", unlink: "conversation_not_found" },
      ],
    ] as const)
      await expect(gateway(answers).outputs.delete(inChat)).rejects.toMatchObject({
        code,
      })
  })
})
