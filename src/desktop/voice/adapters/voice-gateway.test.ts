import { NessaRpcError, NessaVoiceError, type VoiceApi } from "@nessa/client"
import { expect, it } from "vitest"
import { VoiceCallUnknown } from "../application/ports"
import { voiceGateway, voiceKeyGateway } from "./voice-gateway"

const refusing = (code: string) =>
  voiceKeyGateway(async () => ({
    voice: {
      status: () =>
        Promise.reject(
          new NessaVoiceError("voice.status", new NessaRpcError(code, code)),
        ),
    } as unknown as VoiceApi,
  }))

it("says a locked vault is fixed by unlocking", async () => {
  expect(await refusing("vault_locked").read()).toEqual({
    kind: "refused",
    sentence: "Nessa is locked.",
    fix: "unlock",
  })
})

it("offers no fix for a refusal the person cannot clear in place", async () => {
  expect(await refusing("forbidden").read()).toMatchObject({ kind: "refused", fix: null })
})

it("answers a decision call's read, or says why it was refused", async () => {
  const reading = (answer: () => Promise<unknown>) =>
    voiceGateway(async () => ({
      voice: { read: () => answer() } as unknown as VoiceApi,
    }))
  const askId = "a".repeat(32)
  expect(
    await reading(async () => ({ text: "notes.md", next: 16_000 })).read(
      "g",
      askId,
      "list_files",
      {},
    ),
  ).toEqual({ kind: "read", text: "notes.md", next: 16_000 })
  expect(
    await reading(() =>
      Promise.reject(
        new NessaVoiceError(
          "voice.read",
          new NessaRpcError("voice_grant_unknown", "voice_grant_unknown"),
        ),
      ),
    ).read("g", askId, "list_files", {}),
  ).toEqual({ kind: "refused", sentence: "This call can’t read anymore." })
})

it("DVOICE-006: only a call the gateway no longer knows is told apart from a failed renewal", async () => {
  const renewing = (code: string) =>
    voiceGateway(async () => ({
      voice: {
        renewCall: () =>
          Promise.reject(
            new NessaVoiceError("voice.renewCall", new NessaRpcError(code, code)),
          ),
      } as unknown as VoiceApi,
    })).renewCall("g")
  await expect(renewing("voice_grant_unknown")).rejects.toBeInstanceOf(VoiceCallUnknown)
  await expect(renewing("temporarily_unavailable")).rejects.toBeInstanceOf(
    NessaVoiceError,
  )
})
