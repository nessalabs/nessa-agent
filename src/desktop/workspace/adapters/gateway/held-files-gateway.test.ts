import { chatsStay } from "../../model/chat-place"
import {
  CallFailed,
  FileMismatch,
  Refusal,
  type HeldFileParams,
} from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import { artifactIn } from "../../testing"
import { artifactHolder } from "../../model/artifacts"
import { qualifyEntityId } from "../../model/gateway-id"
import { heldFilesGateway } from "./held-files-gateway"

const remoteChat = qualifyEntityId("gw-2", "c1")
const file = { digest: "sha256:d", mediaType: "text/markdown", size: 4 }
const signal = () => new AbortController().signal
const refused = (code: string) =>
  new Refusal("artifacts.read", code, "no", { message: code, listed: true })
const mismatch = () =>
  new CallFailed("artifacts.read", "unreadable", "no", { cause: new FileMismatch() })

function reading(inChat: Error, alone?: Error) {
  const asked: unknown[] = []
  const read = heldFilesGateway(async (gatewayId) => {
    return {
      read: async ({ sessionId: conversationId, artifactId }: HeldFileParams) => {
        asked.push([gatewayId, conversationId ?? { artifactId }])
        if (conversationId !== undefined) throw inChat
        if (alone) throw alone
        return new Blob(["plan"])
      },
    }
  }, chatsStay)
  return { read, asked }
}

describe("[ARTSTORE-011|unit|the-window-reads-without-a-chat-that-is-gone] an artifact's file", () => {
  it.each(["attachment_not_found", "session_deleted", "session_not_found"] as const)(
    "is read by the artifact when its chat answers %s",
    async (code) => {
      const { read, asked } = reading(refused(code))
      const holder = artifactHolder(artifactIn(remoteChat, "a1"))
      expect(await (await read(holder, file, signal())).text()).toBe("plan")
      expect(asked).toEqual([
        ["gw-2", "c1"],
        ["gw-2", { artifactId: "a1" }],
      ])
    },
  )

  it("is not asked for twice when the bytes are damaged, or in a chat's own message", async () => {
    const damaged = reading(mismatch())
    const holder = artifactHolder(artifactIn(remoteChat, "a1"))
    await expect(damaged.read(holder, file, signal())).rejects.toMatchObject({
      reason: "damaged",
    })
    expect(damaged.asked).toHaveLength(1)
    const message = reading(refused("attachment_not_found"))
    await expect(message.read(remoteChat, file, signal())).rejects.toMatchObject({
      reason: "not-held",
    })
    expect(message.asked).toHaveLength(1)
  })

  it("says what the chat answered when the artifact is refused too", async () => {
    for (const alone of ["attachment_not_found", "invalid_request"]) {
      const { read } = reading(refused("session_deleted"), refused(alone))
      const holder = artifactHolder(artifactIn("c1", "a1"))
      await expect(read(holder, file, signal())).rejects.toMatchObject({
        reason: "deleted",
      })
    }
  })

  it("does not say an artifact is gone when its gateway could not answer", async () => {
    const busy = refused("busy")
    const { read } = reading(refused("session_deleted"), busy)
    const holder = artifactHolder(artifactIn("c1", "a1"))
    await expect(read(holder, file, signal())).rejects.not.toMatchObject({
      reason: "deleted",
    })
  })
})
