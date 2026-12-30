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
  type VoiceCalls,
  type VoiceKeyGateway,
} from "./adapters/voice-gateway"
export { watchedVoiceKey, type WatchedVoiceKey } from "./adapters/watched-voice-key"
export { lazyTransports } from "./adapters/lazy-transports"
export { storeConversations } from "./adapters/store-chats"
export { windowActs } from "./adapters/window-acts"
export {
  callOnPill,
  followWithPill,
  type CallPillHost,
  type PillSource,
} from "./application/call-pill"
export { keepCallChat } from "./application/call-chat"
export { voiceDecisionsCallAdapter } from "./adapters/decisions-call-adapter"
export { VoiceProvider, useVoiceStartDecisions } from "./ui/voice-context"
export { LazyVoiceDock as VoiceDock } from "./ui/lazy-voice-dock"
export { useComposerVoice } from "./ui/composer-voice"
