import assert from "node:assert/strict"
import { createHash, randomUUID } from "node:crypto"
import type { Page } from "playwright"
import type { AgentHandle, PersonClient } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { settled } from "./conversations.ts"
import { chatRow } from "./pages/rows.ts"
import { end, say } from "./steps/artifacts.ts"
import { newChat, sendText } from "../src/client-steps.ts"

export const ARTIFACT_ID = /^[0-9a-f]{32}$/

export async function openChat(owner: PersonClient): Promise<string> {
  return (await newChat(owner, { agent: "codex" })).sessionId
}

export async function runTurn(
  owner: PersonClient,
  agent: AgentHandle,
  conversationId: string,
  prompt: string,
  steps: readonly unknown[],
  answer: string,
  abort: AbortSignal,
): Promise<string> {
  await agent.queueTurn({ steps: [...steps, say(answer), end] })
  await sendText(owner, conversationId, prompt)
  assert.equal(await settled(owner, conversationId, prompt, abort), "completed")
  const turn = (await owner.sessions.get({ sessionId: conversationId })).messages.find(
    (each) => each.userText === prompt,
  )
  return (turn?.parts ?? []).map((part) => part.text ?? "").join("")
}

export async function artifactsNamed(
  owner: PersonClient,
  conversationId: string,
  name: string,
) {
  return (
    (await owner.sessions.get({ sessionId: conversationId })).artifacts ?? []
  ).filter((each) => each.name === name)
}

export async function deleteArtifact(
  owner: PersonClient,
  artifactId: string,
): Promise<void> {
  await owner.artifacts.delete({ artifactId }, { requestId: randomUUID() })
}

export function sha256(text: string): string {
  return `sha256:${createHash("sha256").update(text).digest("hex")}`
}

export async function uploadText(
  owner: PersonClient,
  conversationId: string,
  text: string,
  mimeType = "text/markdown",
): Promise<{ readonly digest: string; readonly size: number }> {
  const bytes = Buffer.from(text)
  const file = { digest: sha256(text), mediaType: mimeType, size: bytes.length }
  const { ticket } = await owner.sessions.beginAttachmentUpload({
    sessionId: conversationId,
    ...file,
  })
  if (ticket !== null) {
    await owner.files.upload({ ticket, mediaType: mimeType, bytes: new Blob([bytes]) })
  }
  return { digest: file.digest, size: file.size }
}

export async function revise(
  owner: PersonClient,
  conversationId: string,
  artifactId: string,
  baseVersion: number,
  text: string,
  requestId: string = randomUUID(),
  mimeType = "text/markdown",
) {
  return owner.artifacts.addVersion(
    {
      sessionId: conversationId,
      artifactId,
      ifVersion: baseVersion,
      upload: await uploadText(owner, conversationId, text, mimeType),
      replace: false,
    },
    { requestId },
  )
}

export async function readText(
  owner: PersonClient,
  conversationId: string,
  name: string,
): Promise<string> {
  const [newest] = await artifactsNamed(owner, conversationId, name)
  assert.ok(newest, `${name} is listed`)
  const { digest, mediaType: mimeType, size } = newest
  const bytes = await owner.files.read({
    sessionId: conversationId,
    digest,
    mediaType: mimeType,
    size,
  })
  return Buffer.from(await bytes.arrayBuffer()).toString("utf8")
}

export async function openArtifactWithoutLiveText(
  page: Page,
  conversationId: string,
  name: string,
  abort: AbortSignal,
): Promise<void> {
  let refused = 0
  await page.routeWebSocket(/\/(?:browser\/session|connection)(?:\?|$)/, (socket) => {
    const server = socket.connectToServer()
    socket.onMessage((raw) => {
      const { id, method } = JSON.parse(String(raw))
      if (method !== "docs.join") return server.send(raw)
      refused += 1
      const error = { code: "not_supported", message: "not_supported" }
      socket.send(JSON.stringify({ type: "res", id, ok: false, error }))
    })
  })
  await page.reload()
  await openArtifactInWindow(page, conversationId, name, abort)
  await waitFor(
    () => refused,
    (count) => count > 0,
    abort,
    "the window to be refused the live text",
  )
}

export async function openArtifactInWindow(
  page: Page,
  conversationId: string,
  name: string,
  abort: AbortSignal,
): Promise<void> {
  await waitFor(
    () => chatRow(page, conversationId).count(),
    (count) => count > 0,
    abort,
    "the chat to be listed in the window",
  )
  await chatRow(page, conversationId).first().click()
  await page.locator(`[data-published-file="${name}"]`).first().click()
}
