import { NessaVoiceError, type VoiceMethod } from "../application/voice-error.js"
import type { RpcRequester } from "../application/session-port.js"
import {
  ProductMethod,
  VoiceCallPlace,
  type VoiceCall,
  type VoiceCallLeaseResult,
  type VoiceReadArguments,
  type VoiceReadResult,
  type VoiceReadTool,
  type VoiceStatus,
} from "../generated/product.js"
import {
  voiceCall,
  voiceLease,
  voiceRead,
  voiceStatus,
} from "../protocol/voice-validate.js"
import { checkedRequests } from "./checked-requests.js"

export type VoiceApi = {
  status(): Promise<VoiceStatus>
  saveKey(key: string): Promise<VoiceStatus>
  forgetKey(): Promise<VoiceStatus>
  startCall(conversationId: string): Promise<VoiceCall>
  startDecisionsCall(): Promise<VoiceCall>
  read(
    grantId: string,
    askId: string,
    tool: VoiceReadTool,
    readArguments: VoiceReadArguments,
  ): Promise<VoiceReadResult>
  renewCall(grantId: string): Promise<VoiceCallLeaseResult>
  endCall(grantId: string): Promise<void>
}

export function createVoiceApi(port: RpcRequester): VoiceApi {
  const session = checkedRequests(port)
  async function call<T>(
    method: VoiceMethod,
    params: Record<string, unknown>,
    read: (value: unknown) => T,
  ): Promise<T> {
    try {
      return read(await session.request(method, params))
    } catch (cause) {
      throw new NessaVoiceError(method, cause)
    }
  }
  return {
    status: () => call(ProductMethod.VoiceStatus, {}, voiceStatus),
    saveKey: (key) => call(ProductMethod.VoiceSaveKey, { key }, voiceStatus),
    forgetKey: () => call(ProductMethod.VoiceForgetKey, {}, voiceStatus),
    startCall: (conversationId) =>
      call(ProductMethod.VoiceStartCall, { conversationId }, voiceCall),
    startDecisionsCall: () =>
      call(ProductMethod.VoiceStartCall, { place: VoiceCallPlace.Decisions }, voiceCall),
    read: (grantId, askId, tool, readArguments) =>
      call(
        ProductMethod.VoiceRead,
        { grantId, askId, tool, arguments: readArguments },
        voiceRead,
      ),
    renewCall: (grantId) =>
      call(ProductMethod.VoiceRenewCall, { grantId }, voiceLease),
    endCall: async (grantId) => {
      await call(ProductMethod.VoiceEndCall, { grantId }, () => undefined)
    },
  }
}
