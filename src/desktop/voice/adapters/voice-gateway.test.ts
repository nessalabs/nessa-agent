import { NessaRpcError, NessaVoiceError, type VoiceApi } from "@nessa/client"
import { expect, it } from "vitest"
import { voiceKeyGateway } from "./voice-gateway"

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
