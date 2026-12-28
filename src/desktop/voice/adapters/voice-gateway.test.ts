import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import { VoiceCallUnknown } from "../application/ports"
import { voiceGateway, voiceKeyGateway } from "./voice-gateway"

const refuses = (code: string) => () => {
  throw refusing(code)
}

const keyOver = (answers: Answers) => {
  const { calls, asked } = answeringClient(answers)
  return { key: voiceKeyGateway(async () => calls), asked }
}

const voiceOver = (answers: Answers) => {
  const { calls, asked } = answeringClient(answers)
  return { voice: voiceGateway(async () => calls), asked }
}

it("says a locked vault is fixed by unlocking", async () => {
  const { key } = keyOver({ "voice.getStatus": refuses("vault_locked") })
  expect(await key.read()).toEqual({
    kind: "refused",
    sentence: "Nessa is locked.",
    fix: "unlock",
  })
})

it("offers no fix for a refusal the person cannot clear in place", async () => {
  const { key } = keyOver({ "voice.getStatus": refuses("not_allowed") })
  expect(await key.read()).toMatchObject({ kind: "refused", fix: null })
})

it("saves and forgets the key, and says when nobody answered", async () => {
  const { key, asked } = keyOver({
    "voice.setKey": () => ({ keySaved: true, model: "voice" }),
    "voice.deleteKey": () => {
      throw losing()
    },
  })
  expect(await key.save("sk-one")).toEqual({ kind: "read", keySaved: true })
  expect(await key.forget()).toEqual({
    kind: "refused",
    sentence: "The gateway didn’t answer. Try again.",
    fix: null,
  })
  expect(asked).toEqual([
    { method: "voice.setKey", params: { key: "sk-one" } },
    { method: "voice.deleteKey", params: {} },
  ])
})

it("answers a decision call's read, or says why it was refused", async () => {
  const askId = "a".repeat(32)
  const { voice, asked } = voiceOver({
    "voice.callTool": () => ({ text: "notes.md", next: 16_000 }),
  })
  expect(await voice.read("g", askId, "list_files", {})).toEqual({
    kind: "read",
    text: "notes.md",
    next: 16_000,
  })
  expect(asked[0]?.params).toEqual({
    grantId: "g",
    askId,
    tool: "list_files",
    arguments: {},
  })
  const ended = voiceOver({ "voice.callTool": refuses("voice_grant_unknown") })
  expect(await ended.voice.read("g", askId, "list_files", {})).toEqual({
    kind: "refused",
    sentence: "This call can’t read anymore.",
  })
})

it("starts a call about a chat or about decisions, and names a refusal's fix", async () => {
  const { voice, asked } = voiceOver({
    "voice.startCall": refuses("voice_key_missing"),
    "voice.renewCall": () => ({ expiresAtMs: 9 }),
    "voice.endCall": () => ({}),
  })
  await expect(voice.startCall("chat")).rejects.toMatchObject({ fix: "key" })
  await expect(voice.startDecisionsCall()).rejects.toMatchObject({ fix: "key" })
  expect(await voice.renewCall("g")).toBe(9)
  await voice.endCall("g")
  expect(asked.map(({ params }) => params)).toEqual([
    { sessionId: "chat", windowTools: true },
    { place: "decisions" },
    { grantId: "g" },
    { grantId: "g" },
  ])
})

it("DVOICE-006: only a call the gateway no longer knows is told apart from a failed renewal", async () => {
  const renewing = (code: string) =>
    voiceOver({ "voice.renewCall": refuses(code) }).voice.renewCall("g")
  await expect(renewing("voice_grant_unknown")).rejects.toBeInstanceOf(VoiceCallUnknown)
  await expect(renewing("temporarily_unavailable")).rejects.not.toBeInstanceOf(
    VoiceCallUnknown,
  )
})
