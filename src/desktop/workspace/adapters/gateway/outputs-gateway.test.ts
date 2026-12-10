import { ConversationErrorCode, NessaConversationMutationError } from "@nessa/client"
import { describe, expect, it } from "vitest"
import { outputsGateway, type OutputsClient } from "./outputs-gateway"

const SESSION = "local:00000000-0000-4000-8000-000000000001"
const ARTIFACT = "0123456789abcdef0123456789abcdef"

function refusing(code: ConversationErrorCode | undefined): OutputsClient {
  return {
    conversation: {
      unpublish: () =>
        Promise.reject(
          Object.assign(
            Object.create(NessaConversationMutationError.prototype) as object,
            { code },
          ),
        ),
    },
  } as unknown as OutputsClient
}

describe("deleting a published output", () => {
  it("counts an artifact another window already deleted as deleted", async () => {
    const outputs = outputsGateway({
      local: async () => refusing(ConversationErrorCode.ArtifactNotFound),
    })
    await expect(outputs.unpublish(SESSION, ARTIFACT)).resolves.toBeUndefined()
  })

  it("passes on any other refusal", async () => {
    const outputs = outputsGateway({
      local: async () => refusing(ConversationErrorCode.VersionCap),
    })
    await expect(outputs.unpublish(SESSION, ARTIFACT)).rejects.toBeInstanceOf(
      NessaConversationMutationError,
    )
  })
})
