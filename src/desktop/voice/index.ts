/** Voice chat: a realtime call from a conversation's composer. See `docs/design/voice-chat.md`. */
export {
  VoiceController,
  type VoiceSnapshot,
  type VoicePhase,
} from "./application/voice-controller"
export type {
  RealtimeTransports,
  VoiceConversations,
  VoiceGateway,
} from "./application/ports"
export {
  voiceGateway,
  voiceKeyGateway,
  type VoiceClient,
  type VoiceKeyGateway,
} from "./adapters/voice-gateway"
export { watchedVoiceKey, type WatchedVoiceKey } from "./adapters/watched-voice-key"
export { webrtcTransport } from "./adapters/webrtc-transport"
export { scriptedTransport } from "./adapters/scripted-transport"
export { storeConversations } from "./adapters/store-chats"
export { followCallWithPill, type CallPillHost } from "./application/call-pill"
export { keepCallChat } from "./application/call-chat"
export { voiceDecisionsCallAdapter } from "./adapters/decisions-call-adapter"
export { VoiceProvider, useVoiceStartDecisions } from "./ui/voice-context"
export { VoiceDock } from "./ui/voice-dock"
export { useComposerVoice } from "./ui/composer-voice"
