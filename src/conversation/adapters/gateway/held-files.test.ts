import {
  CallFailed,
  FileMismatch,
  Refusal,
  type ClientFiles,
} from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import { ConversationUnavailableError, HeldFileReadError } from "../../application/ports"
import type { PublishedFile } from "../../model"
import { heldFileReader } from "./held-files"

const file = { digest: `sha256:${"a".repeat(64)}`, mimeType: "image/png", size: 3 }

const refused = (code: string) =>
  new Refusal("artifact.read", code, "no", { message: code, listed: true })
const failed = (reason: CallFailed["reason"], cause?: Error) =>
  new CallFailed("artifact.read", reason, "no", { cause })

describe("heldFileReader", () => {
  it("hands back what the client verified, asked for exactly the file named", async () => {
    const bytes = new Blob(["abc"], { type: "image/png" })
    const ask = vi.fn(async () => bytes)
    const signal = new AbortController().signal
    const read = heldFileReader(() => ({ read: ask }))
    // A published file's name and turn are for people; only what it is held as is asked.
    const published: PublishedFile = { ...file, name: "x.png", executionId: "e" }
    expect(await read("conversation", published, signal)).toBe(bytes)
    expect(ask).toHaveBeenLastCalledWith(
      { conversationId: "conversation", ...file },
      { signal },
    )
    await read({ artifactId: "a1" }, published, signal)
    expect(ask).toHaveBeenLastCalledWith({ artifactId: "a1", ...file }, { signal })
  })

  it.each([
    ["a file not held", refused("attachment_not_found"), "not-held"],
    ["a deleted chat", refused("conversation_deleted"), "deleted"],
    ["other bytes", failed("unreadable", new FileMismatch()), "damaged"],
    ["a busy gateway", refused("temporarily_unavailable"), "unavailable"],
    ["an unknown code", refused("constructor"), "unavailable"],
    ["a lost connection", failed("lost"), "unavailable"],
    ["an answer it can't read", failed("unreadable"), "unavailable"],
    ["a reader who left", failed("cancelled"), "unavailable"],
  ] as const)("says %s as its own word", async (_name, cause, reason) => {
    const read = heldFileReader(() => ({ read: () => Promise.reject(cause) }))
    const error = await read("c", file, new AbortController().signal).catch(
      (error: unknown) => error,
    )
    expect(error).toBeInstanceOf(HeldFileReadError)
    expect(error).toMatchObject({ reason, cause })
  })

  it("says there is no client to ask as unavailable", async () => {
    const read = heldFileReader(() => {
      throw new ConversationUnavailableError()
    })
    await expect(read("c", file, new AbortController().signal)).rejects.toMatchObject({
      reason: "unavailable",
    })
  })
})

it("stops waiting for a client still connecting once the read is abandoned", async () => {
  const read = heldFileReader(() => new Promise<ClientFiles>(() => {}))
  const reading = new AbortController()
  const result = read("c", file, reading.signal).catch((error: unknown) => error)
  reading.abort()
  expect(await result).toMatchObject({ reason: "unavailable" })
})
