/**
 * What a voice call needs from outside the window's own code, each injected
 * from composition (`main.tsx` via `createDesktopDependencies`) with a
 * substitute in tests. The call's rules are `VoiceController`'s.
 */
import type {
  VoiceCall,
  VoiceReadArguments,
  VoiceReadTool,
  VoiceTransport,
} from "@nessa/client"

/** One realtime event, in OpenAI's realtime vocabulary, either way. */
export type RealtimeEvent = { readonly type: string } & Record<string, unknown>

/** An open call: realtime events both ways, and its audio's controls. */
export interface RealtimeConnection {
  send(event: RealtimeEvent): void
  /** Every event the provider sends, in order. Set once, before any arrives. */
  onEvent(listener: (event: RealtimeEvent) => void): void
  /** The call ended from the far side or the network. Not called after `close`. */
  onClosed(listener: () => void): void
  /** How loud the person (`input`) and the voice (`output`) are now, 0–1. */
  levels(): { readonly input: number; readonly output: number }
  setMicrophone(on: boolean): void
  setSpeaker(on: boolean): void
  /** Looks at the call's own audio, for a call that has heard nothing yet. */
  check(): Promise<CallCheck>
  close(): void
}

/** What an open call can say about its audio, each from its own evidence. */
export interface CallCheck {
  /** The provider has sent at least one event since the call opened. */
  readonly answered: boolean
  /**
   * The microphone is still handing over sound: its track is live and the
   * system has not muted it; null when it cannot tell.
   */
  readonly microphoneLive: boolean | null
  /** The call's audio is going out to the provider now; null when it cannot tell. */
  readonly audioSent: boolean | null
  /** Sound is coming from the microphone now; null when it cannot tell. */
  readonly microphoneSound: boolean | null
}

/** Why a transport could not open a call, said to the person. */
export class TransportRefused extends Error {
  constructor(
    readonly sentence: string,
    readonly reason: "connection" | "microphone-busy" = "connection",
  ) {
    super(sentence)
    this.name = "TransportRefused"
  }
}

/** Opens a call the gateway minted. Throws `TransportRefused` when it cannot. */
export interface RealtimeTransport {
  connect(call: VoiceCall, signal: AbortSignal): Promise<RealtimeConnection>
}

/** Every transport the gateway may name, so one it adds is a type error here. */
export type RealtimeTransports = Readonly<Record<VoiceTransport, RealtimeTransport>>

/** What fixes a refused call where it was refused. */
export type VoiceFix = "key" | "unlock"

/** Why the gateway started no call, said to the person. */
export class VoiceStartRefused extends Error {
  /**
   * `fix`: what the person can do right there to start it — save an
   * OpenAI key (none is saved, or OpenAI refused the one that is), or
   * unlock Nessa's vault — so the notice offers it in place.
   */
  constructor(
    readonly sentence: string,
    readonly fix: VoiceFix | null = null,
  ) {
    super(sentence)
    this.name = "VoiceStartRefused"
  }
}

/** What a decision call's read answered: text to read, or why not, said to the voice. */
export type VoiceReadAnswer =
  | { readonly kind: "read"; readonly text: string; readonly more: boolean }
  | { readonly kind: "refused"; readonly sentence: string }

/**
 * The gateway's side of a call. `startCall` throws `VoiceStartRefused` when
 * refused; given `askId`, the call is about that one waiting decision and
 * its reads go through `read` with the grant it answered.
 */
export interface VoiceGateway {
  startCall(conversationId: string, askId?: string): Promise<VoiceCall>
  read(
    grantId: string,
    tool: VoiceReadTool,
    readArguments: VoiceReadArguments,
  ): Promise<VoiceReadAnswer>
}

/** What a decision call fills in for the person: a choice by its number from 1, or their own words. */
export type VoicePick = { readonly choice: number } | { readonly own: string }

/** What became of a pick: filled in, refused because the answer is decided or going, or no such choice. */
export type PickOutcome = "filled" | "locked" | "no_such_choice"

/**
 * The one decision a decision call is about, as the window holds it. The
 * person's draft is the Decisions viewer's: a pick only fills it, as a click
 * would, and is refused once the answer is decided or on its way. Nothing
 * here sends.
 */
export interface VoiceDecision {
  readonly askId: string
  pick(pick: VoicePick): PickOutcome
  /** Null while the ask waits; once it does not, what was decided, in words. */
  decided(): string | null
  /** Each time the decision may have changed. Answers how to stop listening. */
  onChange(listener: () => void): () => void
  /** Pauses the decision's auto-pick for the call; resolves at once when it has none due. */
  hold(): Promise<void>
}

/** How an agent's turn ended, as the voice is told. */
export type TurnEnd = "finished" | "stopped" | "failed"

/** What the agent said when a turn ended. */
export interface AgentReply {
  readonly text: string
  readonly ended: TurnEnd
}

/** What became of a message sent: taken, refused, or no answer to say. */
export type SendResult = "sent" | "not_sent" | "unknown"

/**
 * A turn as the conversation shows it now: not there (still on its way, or
 * gone past what the window holds), waiting or at work, or ended with what
 * the agent said.
 */
export type TurnState =
  | { readonly kind: "absent" }
  | { readonly kind: "open" }
  | { readonly kind: "ended"; readonly reply: AgentReply }

/** A message sent, and the turn it started, named by that message. */
export interface Sent {
  readonly result: SendResult
  readonly turn: string
}

/**
 * The conversation a call talks to, through the same commands the composer
 * uses: a message sent here is one the person typed. Whether a turn has
 * ended, and what it said, is the conversation's to say, by the turn's own
 * name, never guessed from its text or from when the chat went quiet.
 */
export interface VoiceConversation {
  /** Sends `text` as the person's message. */
  send(text: string): Promise<Sent>
  /** Stops the running turn, and withdraws the queued ones; whether there was one. */
  stop(): Promise<boolean>
  /** The latest turns, as plain text for the voice's context. */
  recentTurns(): string
  /** Where `turn` stands in the conversation the window holds now. */
  turnState(turn: string): TurnState
  /** Each time the conversation changes. Answers how to stop listening. */
  onChange(listener: () => void): () => void
}

/** The window's conversations, by session id. */
export type VoiceConversations = (sessionId: string) => VoiceConversation

/** Timers, so tests can run the transcript wait without waiting. */
export interface VoiceTimers {
  setTimeout(run: () => void, ms: number): unknown
  clearTimeout(handle: unknown): void
}
