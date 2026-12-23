import {
  NessaHeldFileError,
  NessaRpcError,
  type AttachmentApi,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { artifactHolder, artifactIn } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"
import { heldFilesGateway } from "./held-files-gateway"

const remoteChat = qualifyEntityId("gw-2", "c1")
const file = { digest: "sha256:d", mimeType: "text/markdown", size: 4 }
const signal = () => new AbortController().signal

function reading(refusal: NessaHeldFileError["code"], alone?: NessaHeldFileError) {
  const asked: unknown[] = []
  const read = heldFilesGateway(async (gatewayId) => {
    return {
      fetch: async (holder: unknown) => {
        asked.push([gatewayId, holder])
        if (typeof holder === "string") throw new NessaHeldFileError(refusal)
        if (alone) throw alone
        return new Blob(["plan"])
      },
    } as unknown as AttachmentApi
  })
  return { read, asked }
}

describe("[ARTSTORE-011|unit|the-window-reads-without-a-chat-that-is-gone] an artifact's file", () => {
  it.each(["not_held", "conversation_deleted", "conversation_not_found"] as const)(
    "is read by the artifact when its chat answers %s",
    async (refusal) => {
      const { read, asked } = reading(refusal)
      const holder = artifactHolder(artifactIn(remoteChat, "a1"))
      expect(await (await read(holder, file, signal())).text()).toBe("plan")
      expect(asked).toEqual([
        ["gw-2", "c1"],
        ["gw-2", { artifactId: "a1" }],
      ])
    },
  )

  it("is not asked for twice when the bytes are damaged, or in a chat's own message", async () => {
    const damaged = reading("integrity")
    const holder = artifactHolder(artifactIn(remoteChat, "a1"))
    await expect(damaged.read(holder, file, signal())).rejects.toMatchObject({
      reason: "damaged",
    })
    expect(damaged.asked).toHaveLength(1)
    const message = reading("not_held")
    await expect(message.read(remoteChat, file, signal())).rejects.toMatchObject({
      reason: "not-held",
    })
    expect(message.asked).toHaveLength(1)
  })

  it("says what the chat answered when the artifact is refused too", async () => {
    const guests = new NessaRpcError("invalid_request", "name the chat")
    for (const refused of [
      new NessaHeldFileError("not_held"),
      new NessaHeldFileError("unavailable", guests),
    ]) {
      const { read } = reading("conversation_deleted", refused)
      const holder = artifactHolder(artifactIn("c1", "a1"))
      await expect(read(holder, file, signal())).rejects.toMatchObject({
        reason: "deleted",
      })
    }
  })

  it("does not say an artifact is gone when its gateway could not answer", async () => {
    const busy = new NessaHeldFileError("temporarily_unavailable")
    const { read } = reading("conversation_deleted", busy)
    const holder = artifactHolder(artifactIn("c1", "a1"))
    await expect(read(holder, file, signal())).rejects.not.toMatchObject({
      reason: "deleted",
    })
  })
})
