import {
  refusalAmong,
  VoiceCallPlace,
  VoiceRefusalCode,
  type ClientGroups,
  type VoiceCall,
  type VoiceRefusalCode as VoiceRefusal,
} from "@nessa/client/internal"
import {
  VoiceCallUnknown,
  VoiceStartRefused,
  type VoiceFix,
  type VoiceGateway,
  type VoiceReadAnswer,
} from "../application/ports"

export type VoiceCalls = Pick<ClientGroups, "voice">

const refusalOf = refusalAmong(VoiceRefusalCode)

const refusals: Record<VoiceRefusal, string> = {
  [VoiceRefusalCode.NotSupported]: "Voice isn’t available on this gateway.",
  [VoiceRefusalCode.VoiceKeyMissing]: "Voice calls need an OpenAI API key.",
  [VoiceRefusalCode.VoiceKeyRejected]: "OpenAI refused the saved key.",
  [VoiceRefusalCode.VoiceUnreachable]:
    "Couldn’t reach OpenAI. Check the connection and try again.",
  [VoiceRefusalCode.Unavailable]: "Couldn’t read or change the saved key. Try again.",
  [VoiceRefusalCode.AuditUnavailable]:
    "Couldn’t keep a record of this, so nothing changed. Try again.",
  [VoiceRefusalCode.VaultLocked]: "Nessa is locked.",
  [VoiceRefusalCode.Forbidden]: "This window isn’t allowed to use voice.",
  [VoiceRefusalCode.Unauthorized]: "This window isn’t allowed to use voice.",
  [VoiceRefusalCode.InvalidRequest]: "The gateway didn’t understand the request.",
  [VoiceRefusalCode.TemporarilyUnavailable]: "The gateway is busy. Try again.",
  [VoiceRefusalCode.SessionNotFound]: "This chat isn’t there anymore.",
  [VoiceRefusalCode.DecisionNotWaiting]: "This decision isn’t waiting anymore.",
  [VoiceRefusalCode.VoiceGrantUnknown]: "This call can’t read anymore.",
}

const unanswered = "The gateway didn’t answer. Try again."

/** The sentence for a voice method that did not answer with a result. */
export function voiceRefusalSentence(error: unknown): string {
  const refusal = refusalOf(error)
  return refusal ? refusals[refusal] : unanswered
}

/** What the person can do in place about a refusal, if anything. */
function fixFor(error: unknown): VoiceFix | null {
  switch (refusalOf(error)) {
    case VoiceRefusalCode.VoiceKeyMissing:
    case VoiceRefusalCode.VoiceKeyRejected:
      return "key"
    case VoiceRefusalCode.VaultLocked:
      return "unlock"
    default:
      return null
  }
}

export function voiceGateway(connected: () => Promise<VoiceCalls>): VoiceGateway {
  return {
    async startCall(conversationId: string): Promise<VoiceCall> {
      try {
        return await (await connected()).voice.startCall({ sessionId: conversationId })
      } catch (error) {
        throw new VoiceStartRefused(voiceRefusalSentence(error), fixFor(error))
      }
    },
    async startDecisionsCall(): Promise<VoiceCall> {
      try {
        return await (
          await connected()
        ).voice.startCall({
          place: VoiceCallPlace.Decisions,
        })
      } catch (error) {
        throw new VoiceStartRefused(voiceRefusalSentence(error), fixFor(error))
      }
    },
    async read(grantId, askId, tool, readArguments): Promise<VoiceReadAnswer> {
      try {
        const answer = await (
          await connected()
        ).voice.callTool({ grantId, askId, tool, arguments: readArguments })
        return answer.next === undefined
          ? { kind: "read", text: answer.text }
          : { kind: "read", text: answer.text, next: answer.next }
      } catch (error) {
        return { kind: "refused", sentence: voiceRefusalSentence(error) }
      }
    },
    async renewCall(grantId): Promise<number> {
      try {
        const answer = await (await connected()).voice.renewCall({ grantId })
        return answer.expiresAtMs
      } catch (error) {
        throw refusalOf(error) === VoiceRefusalCode.VoiceGrantUnknown
          ? new VoiceCallUnknown()
          : error
      }
    },
    async endCall(grantId): Promise<void> {
      await (await connected()).voice.endCall({ grantId })
    },
  }
}

/** Whether a key is saved, or why the gateway would not say. */
export type VoiceKeyOutcome =
  | { readonly kind: "read"; readonly keySaved: boolean }
  | { readonly kind: "refused"; readonly sentence: string; readonly fix: VoiceFix | null }

/** The key, as Settings manages it. */
export interface VoiceKeyGateway {
  read(): Promise<VoiceKeyOutcome>
  save(key: string): Promise<VoiceKeyOutcome>
  forget(): Promise<VoiceKeyOutcome>
}

export function voiceKeyGateway(connected: () => Promise<VoiceCalls>): VoiceKeyGateway {
  const ask = async (
    run: (voice: ClientGroups["voice"]) => Promise<{ keySaved: boolean }>,
  ): Promise<VoiceKeyOutcome> => {
    try {
      return { kind: "read", keySaved: (await run((await connected()).voice)).keySaved }
    } catch (error) {
      return {
        kind: "refused",
        sentence: voiceRefusalSentence(error),
        fix: fixFor(error),
      }
    }
  }
  return {
    read: () => ask((voice) => voice.getStatus()),
    save: (key) => ask((voice) => voice.setKey({ key })),
    forget: () => ask((voice) => voice.deleteKey()),
  }
}
