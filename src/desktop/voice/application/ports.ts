import type {
  VoiceCall,
  VoicePlace,
  VoiceReadArguments,
  VoiceReadTool,
  VoiceTransport,
} from "@nessa/client/internal"

export type RealtimeEvent = { readonly type: string } & Record<string, unknown>

export interface RealtimeConnection {
  send(event: RealtimeEvent): void
  onEvent(listener: (event: RealtimeEvent) => void): void
  onClosed(listener: () => void): void
  levels(): { readonly input: number; readonly output: number }
  setMicrophone(on: boolean): void
  setSpeaker(on: boolean): void
  check(): Promise<CallCheck>
  close(): void
}

export interface CallCheck {
  readonly answered: boolean
  readonly microphoneLive: boolean | null
  readonly audioSent: boolean | null
  readonly microphoneSound: boolean | null
}

export class TransportRefused extends Error {
  constructor(
    readonly sentence: string,
    readonly reason: "connection" | "microphone-busy" = "connection",
  ) {
    super(sentence)
    this.name = "TransportRefused"
  }
}

export interface RealtimeTransport {
  connect(call: VoiceCall, signal: AbortSignal): Promise<RealtimeConnection>
}

export type RealtimeTransports = Readonly<Record<VoiceTransport, RealtimeTransport>>

export type VoiceFix = "key" | "unlock"

export class VoiceStartRefused extends Error {
  constructor(
    readonly sentence: string,
    readonly fix: VoiceFix | null = null,
  ) {
    super(sentence)
    this.name = "VoiceStartRefused"
  }
}

export class VoiceCallUnknown extends Error {
  constructor() {
    super("The gateway no longer knows this call.")
    this.name = "VoiceCallUnknown"
  }
}

export type VoiceReadAnswer =
  | { readonly kind: "read"; readonly text: string; readonly next?: number }
  | { readonly kind: "refused"; readonly sentence: string }

export interface VoiceGateway {
  startCall(conversationId: string): Promise<VoiceCall>
  startDecisionsCall(): Promise<VoiceCall>
  read(
    grantId: string,
    askId: string,
    tool: VoiceReadTool,
    readArguments: VoiceReadArguments,
  ): Promise<VoiceReadAnswer>
  renewCall(grantId: string): Promise<number>
  endCall(grantId: string): Promise<void>
}

export interface VoiceDecisionsSession {
  act(
    act: import("../../workspace/model/decisions-call").CallAct,
  ): import("../../workspace/model/decisions-call").CallActAnswer
  active?(): boolean
}

export type WindowActAnswer =
  "opened" | "nothing_found" | "not_an_address" | "not_available"

export interface VoiceWindow {
  openBrowserTab(address: string): WindowActAnswer
  openPlace(place: VoicePlace, about: string): Promise<WindowActAnswer>
}

export type TurnEnd = "finished" | "stopped" | "failed"

export interface AgentReply {
  readonly text: string
  readonly ended: TurnEnd
}

export type SendResult = "sent" | "not_sent" | "unknown"

export type StopAnswer = "stopped" | "nothing_running" | "could_not_stop" | "unknown"

export type TurnState =
  | { readonly kind: "absent" }
  | { readonly kind: "open" }
  | { readonly kind: "ended"; readonly reply: AgentReply }

export interface Sent {
  readonly result: SendResult
  readonly turn: string
}

export interface VoiceConversation {
  send(text: string): Promise<Sent>
  stop(): Promise<StopAnswer>
  recentTurns(): string
  turnState(turn: string): TurnState
  onChange(listener: () => void): () => void
}

export type VoiceConversations = (sessionId: string) => VoiceConversation

export interface VoiceTimers {
  setTimeout(run: () => void, ms: number): unknown
  clearTimeout(handle: unknown): void
}
