/**
 * The window's voice call: the one owner of whether a call is open, what
 * was heard and not yet sent, and when the voice may speak
 * (`docs/design/voice-chat.md`, rows V1–V17).
 *
 * The voice is a coordinator. It decides when the person asked the agent for
 * something and calls `send_to_agent`; this sends the person's own
 * transcribed words, tidied, as the composer would. When the agent's turn
 * ends, its reply is handed to the voice to talk about. The voice never
 * writes the message itself, so the agent reads what was said.
 *
 * A decision call is about one waiting decision (`VoiceDecision`): the
 * voice helps the person think, reads through the call's grant, and may
 * fill in the person's answer, but never messages the agent
 * (`design/features/desktop/decision-voice-call.md`).
 */
import { VoiceReadTool, VoiceToolName, type VoiceReadArguments } from "@nessa/client"
import type { VoicePhase } from "../model/phase"
import { tidy } from "../model/tidy"
import {
  TransportRefused,
  VoiceStartRefused,
  type VoiceFix,
  type AgentReply,
  type CallCheck,
  type RealtimeConnection,
  type RealtimeEvent,
  type RealtimeTransports,
  type VoiceConversation,
  type VoiceConversations,
  type VoiceDecision,
  type VoiceGateway,
  type VoicePick,
  type VoiceTimers,
} from "./ports"

/** How long `send_to_agent` waits for a transcript it covers (V9). */
export const TRANSCRIPT_WAIT_MS = 5_000
/** The most of a reply the voice is handed; the rest is on screen. */
export const MAX_REPLY_CHARS = 8_000
/** How many lines of what was said a paused call keeps to resume with. */
export const RECAP_LINES = 24
/** The most of one line of what was said a paused call keeps. */
export const RECAP_LINE_CHARS = 600
/** How many lines of what was said the call's transcript keeps for the person. */
export const TRANSCRIPT_LINES = 200
/** How many times a decision call asks for its decision's auto-pick to pause. */
const HOLD_ATTEMPTS = 2
/** How long a decision call that was told the decision waits for the voice to say so before it ends. */
export const DECIDED_GRACE_MS = 8_000
/** How a resumed call's recap begins, so the voice carries on, not starts over. */
export const RESUMED =
  "The person paused this call and has now resumed it. Carry on from where it was; do not greet them again. What was said in the call before the pause:"

export type { VoicePhase }

/** One line of what was said in a call: the person's words, or the voice's. */
export interface VoiceLine {
  readonly who: "person" | "voice"
  readonly text: string
}

export interface VoiceSnapshot {
  readonly phase: VoicePhase
  /** The conversation the call talks to, or failed or dropped on; null when idle. */
  readonly sessionId: string | null
  /** The decision a decision call is about; null for a call about a chat. */
  readonly askId: string | null
  /** The person's words as they are heard, until their turn is written down. */
  readonly hearing: string
  /** What the voice is saying now. */
  readonly saying: string
  /**
   * What was said in this call so far, oldest first, once each line is
   * written down: the person's turns as transcribed, the voice's as said.
   * Kept through a pause; a call that ends takes it with it.
   */
  readonly transcript: readonly VoiceLine[]
  readonly microphoneOn: boolean
  readonly speakerOn: boolean
  /** Why the call failed or dropped, for the person. */
  readonly notice: string | null
  /** V18: why an open call that has heard nothing may not hear the person. */
  readonly hint: string | null
  /** What fixes a failed call in place (a key, or unlocking), so the notice offers it. */
  readonly fix: VoiceFix | null
}

/** What `send_to_agent` and `stop_agent` answer the voice. */
export type ToolOutcome =
  | "sent"
  | "not_sent"
  /** The gateway did not answer: the message may or may not have gone. */
  | "unknown"
  | "nothing_heard"
  | "stopped"
  | "nothing_running"
  | "unknown_tool"

const idle: VoiceSnapshot = {
  phase: "idle",
  sessionId: null,
  askId: null,
  hearing: "",
  saying: "",
  transcript: [],
  microphoneOn: true,
  speakerOn: true,
  notice: null,
  hint: null,
  fix: null,
}

/** V18: how long an open call waits for the person's voice before it looks why not. */
export const HEARING_CHECK_MS = 12_000

/**
 * V18: what to tell the person about a call that has heard nothing, from
 * what the call found about its own audio; null when nothing looks wrong.
 * The far end is checked first: a call nobody answers needs no microphone.
 * Then the nearest cause first: the microphone itself, what leaves for the
 * provider, and last whether there is any sound to send.
 */
export function hearingHint(found: CallCheck): string | null {
  if (!found.answered) return "OpenAI isn’t answering this call. End it and try again."
  // Before what is sent: a microphone the system took away sends nothing,
  // and saying only that would point at the network.
  if (found.microphoneLive === false)
    return "The system stopped giving Nessa the microphone. Check that no other app took it, then end the call and try again."
  if (found.audioSent === false)
    return "Your voice isn’t being sent to OpenAI. End the call and try again."
  if (found.microphoneSound === false)
    return "No sound is coming from the microphone. Check the input in System Settings › Sound."
  return null
}

const silent = { input: 0, output: 0 } as const

/** One user item the voice's model heard: its transcript once written down. */
interface Heard {
  text: string | null
  sent: boolean
}

/** A call from start to end. A newer call, or an end, makes it stale. */
interface Call {
  readonly generation: number
  readonly sessionId: string
  readonly conversation: VoiceConversation
  /** The decision a decision call is about, and the grant its reads name. */
  readonly decision: VoiceDecision | null
  grantId: string | null
  /** A decision call was told the decision, once, and ends when the voice has said so. */
  toldDecided: boolean
  /** Reads on their way for the voice (shown as working). */
  reading: number
  connection: RealtimeConnection | null
  stopWatching: (() => void) | null
  /** User items in the order the provider committed them. */
  readonly order: string[]
  readonly heard: Map<string, Heard>
  /** Waiting `send_to_agent`s, told when a transcript arrives. */
  readonly waiters: Set<() => void>
  readonly timers: Set<unknown>
  /**
   * Aborted when the call ends or pauses, so a connect still under way lets
   * go. Each connect has its own.
   */
  abort: AbortController
  /**
   * Hung up with the provider by the person, and kept to resume: nothing
   * is billed while paused. What reaches the conversation meanwhile — a
   * send already admitted, a reply — is kept and handed over on resume.
   */
  paused: boolean
  /** Which connect is the call's own; a connect from before a pause is dropped. */
  attempt: number
  /** What the person and the voice said, oldest first, to resume with. */
  readonly recap: string[]
  responding: boolean
  /** The `event_id` of the `response.create` not yet answered or refused. */
  awaitingCreated: string | null
  responseQueued: boolean
  /** Sends on their way to the agent, not answered yet (shown as working). */
  sending: number
  /**
   * `send_to_agent`s admitted and not yet answered, including those still
   * waiting for a transcript or for an earlier send. No reply is handed
   * over while any is (V12).
   */
  pending: number
  /**
   * The last `send_to_agent` admitted, settled once it has sent or given
   * up. Each send waits for the one before it, transcript wait included,
   * so a later request never reaches the agent ahead of an earlier one.
   */
  sends: Promise<void>
  /**
   * How many times the voice asked to stop. A send admitted before a stop
   * and not yet on its way is withdrawn, so a stop is never undone by a
   * request the person made before it (V13).
   */
  stops: number
  /** The send on its way to the agent now, which a stop waits out. */
  dispatching: Promise<unknown> | null
  /**
   * The turns the voice started, by their names, whose answer it has not
   * handed over. Whether each has ended is the conversation's to say; once
   * every one has, what they said is handed over together (V11, V12). A
   * turn typed in the composer is never among them, so it is not read out.
   */
  readonly waiting: string[]
  /** Each waiting turn's end, kept once seen: the view may later leave it out. */
  readonly ends: Map<string, AgentReply>
  /** Waiting turns the conversation has shown, so one gone from it since has ended. */
  readonly seen: Set<string>
  /** How many responses this call asked for, to name each. */
  responses: number
  /** The provider has heard the person start speaking at least once. */
  heardSpeech: boolean
  /** V18: the hearing check waiting to run, if any. */
  hearingCheck: unknown
  /** How many times the microphone was turned on or off, so a check across one is dropped. */
  mutes: number
}

export interface VoiceControllerDependencies {
  readonly gateway: VoiceGateway
  readonly transports: RealtimeTransports
  readonly conversations: VoiceConversations
  readonly timers: VoiceTimers
}

export class VoiceController {
  private state: VoiceSnapshot = idle
  private call: Call | null = null
  private generation = 0
  private readonly listeners = new Set<() => void>()
  /** How many panes show each conversation's call. */
  private readonly shown = new Map<string, number>()
  /** A change of what the panes show is waiting to be told. */
  private shownSettling = false
  /** `chatShown`: what the panes showed of the call's conversation when they last settled. */
  private shownTold = false

  constructor(private readonly dependencies: VoiceControllerDependencies) {}

  snapshot(): VoiceSnapshot {
    return this.state
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  levels(): { readonly input: number; readonly output: number } {
    return this.call?.connection?.levels() ?? silent
  }

  /**
   * V1: start a call about `sessionId`, ending any other first; given
   * `decision`, a decision call about that one waiting decision.
   */
  async start(sessionId: string, decision?: VoiceDecision): Promise<void> {
    if (this.call) this.end()
    const generation = ++this.generation
    const call: Call = {
      generation,
      sessionId,
      conversation: this.dependencies.conversations(sessionId),
      decision: decision ?? null,
      grantId: null,
      toldDecided: false,
      reading: 0,
      connection: null,
      stopWatching: null,
      order: [],
      heard: new Map(),
      waiters: new Set(),
      timers: new Set(),
      abort: new AbortController(),
      paused: false,
      attempt: 0,
      recap: [],
      responding: false,
      awaitingCreated: null,
      responseQueued: false,
      sending: 0,
      pending: 0,
      sends: Promise.resolve(),
      stops: 0,
      dispatching: null,
      waiting: [],
      ends: new Map(),
      seen: new Set(),
      responses: 0,
      heardSpeech: false,
      hearingCheck: null,
      mutes: 0,
    }
    this.call = call
    this.set({ ...idle, phase: "connecting", sessionId, askId: decision?.askId ?? null })
    if (decision) this.hold(call, decision, HOLD_ATTEMPTS)
    await this.connect(call, false)
  }

  /** DVOICE-006: a decision call pauses its decision's auto-pick from its start, trying again once. */
  private hold(call: Call, decision: VoiceDecision, attempts: number): void {
    decision.hold().catch(() => {
      if (this.call === call && attempts > 1) this.hold(call, decision, attempts - 1)
    })
  }

  /**
   * Pauses the open call: it hangs up with the provider, so nothing is
   * billed and the microphone is let go, and is kept to resume. What was
   * said is kept with it, and the chat it talks to is still followed.
   */
  pause(): void {
    const call = this.call
    if (!call || call.paused) return
    call.paused = true
    // A connect under way (the call was still connecting) is dropped.
    call.attempt++
    call.abort.abort()
    if (call.hearingCheck !== null) {
      call.timers.delete(call.hearingCheck)
      this.dependencies.timers.clearTimeout(call.hearingCheck)
      call.hearingCheck = null
    }
    call.connection?.close()
    call.connection = null
    // Speech the old connection had not written down never will be: it is
    // nothing heard, so a send waiting on it goes on at once (V9) and a
    // later send does not wait for it.
    for (const heard of call.heard.values()) if (heard.text === null) heard.text = ""
    for (const wake of [...call.waiters]) wake()
    // A response asked of the old connection is not answered there now.
    call.responding = false
    call.awaitingCreated = null
    call.responseQueued = false
    call.reading = 0
    this.update(call, { hearing: "", saying: "", hint: null })
  }

  /**
   * Resumes a paused call: a new connection to the provider, handed the
   * chat so far and what was said in the call before the pause, so the
   * voice carries on. Replies that came while paused are handed over.
   */
  async resume(): Promise<void> {
    const call = this.call
    if (!call || !call.paused) return
    call.paused = false
    await this.connect(call, true)
  }

  /** Opens the call's connection: when it starts, and each time it resumes. */
  private async connect(call: Call, resumed: boolean): Promise<void> {
    const attempt = ++call.attempt
    const abort = new AbortController()
    call.abort = abort
    // Not ended, not paused, and no newer connect since.
    const live = () => this.current(call) && call.attempt === attempt && !call.paused
    if (resumed) this.update(call)
    let grant
    try {
      const gateway = this.dependencies.gateway
      grant = await (call.decision
        ? gateway.startCall(call.sessionId, call.decision.askId)
        : gateway.startCall(call.sessionId))
    } catch (error) {
      // V2
      if (live())
        this.fail(
          error instanceof VoiceStartRefused
            ? error.sentence
            : resumed
              ? "Couldn’t resume the call."
              : "Couldn’t start the call.",
          error instanceof VoiceStartRefused ? error.fix : null,
        )
      return
    }
    if (!live()) return // V5
    if (call.decision && grant.grantId === undefined) {
      this.fail(resumed ? "Couldn’t resume the call." : "Couldn’t start the call.")
      return
    }
    call.grantId = grant.grantId ?? null
    let connection: RealtimeConnection
    try {
      connection = await this.dependencies.transports[grant.transport].connect(
        grant,
        abort.signal,
      )
    } catch (error) {
      // V3
      if (live())
        this.fail(
          error instanceof TransportRefused
            ? error.sentence
            : resumed
              ? "Couldn’t resume the call."
              : "Couldn’t connect the call.",
        )
      return
    }
    if (!live()) {
      connection.close() // V5: ended or paused while it connected
      return
    }
    // V4
    call.connection = connection
    call.heardSpeech = false
    connection.onEvent((event) => {
      if (this.current(call) && call.connection === connection)
        this.heardEvent(call, event)
    })
    connection.onClosed(() => {
      // V17
      if (!this.current(call) || call.connection !== connection) return
      this.release(call)
      this.call = null
      this.set({
        ...idle,
        phase: "dropped",
        notice: "The call dropped.",
        sessionId: call.sessionId,
        askId: call.decision?.askId ?? null,
      })
    })
    connection.setMicrophone(this.state.microphoneOn)
    connection.setSpeaker(this.state.speakerOn)
    if (resumed) this.update(call, { hint: null })
    const context = call.decision ? "" : call.conversation.recentTurns().trim()
    if (context) this.tell(call, `Chat so far:\n${context}`)
    if (resumed && call.recap.length > 0)
      this.tell(call, `${RESUMED}\n${call.recap.join("\n")}`)
    const decision = call.decision
    call.stopWatching ??= decision
      ? decision.onChange(() => {
          if (this.current(call)) this.decisionChanged(call)
        })
      : call.conversation.onChange(() => {
          if (this.current(call)) this.replied(call)
        })
    this.update(call)
    this.scheduleHearingCheck(call)
    // What ended while the call was paused is handed over now.
    if (resumed) this.replied(call)
    if (decision) this.decisionChanged(call)
  }

  /**
   * DVOICE-005: the decision stopped waiting, answered here or anywhere
   * else. The voice is told once and says so; then the call ends.
   */
  private decisionChanged(call: Call): void {
    if (!call.decision || call.toldDecided) return
    const decided = call.decision.decided()
    if (decided === null) return
    call.toldDecided = true
    if (call.paused || !call.connection) {
      this.end()
      return
    }
    this.tell(call, `Decided: ${decided}`)
    this.respond(call)
    const handle = this.dependencies.timers.setTimeout(() => {
      call.timers.delete(handle)
      if (this.current(call)) this.end()
    }, DECIDED_GRACE_MS)
    call.timers.add(handle)
  }

  /**
   * V18: a check of the call's audio, `HEARING_CHECK_MS` from now, replacing
   * one already waiting. Scheduled when the call opens and on each unmute.
   */
  private scheduleHearingCheck(call: Call): void {
    if (call.hearingCheck !== null) {
      call.timers.delete(call.hearingCheck)
      this.dependencies.timers.clearTimeout(call.hearingCheck)
    }
    const handle = this.dependencies.timers.setTimeout(() => {
      call.timers.delete(handle)
      call.hearingCheck = null
      void this.checkHearing(call)
    }, HEARING_CHECK_MS)
    call.hearingCheck = handle
    call.timers.add(handle)
  }

  /**
   * V18: a call that has heard nothing yet looks at its own audio. A muted
   * microphone is silent by choice, so a check that ran into a mute is
   * dropped; the unmute schedules another.
   */
  private async checkHearing(call: Call): Promise<void> {
    const connection = call.connection
    const muted = () => !this.state.microphoneOn
    if (!this.current(call) || !connection || call.heardSpeech || muted()) return
    const mutes = call.mutes
    const found = await connection.check().catch(() => null)
    // A check of a connection since paused says nothing of the call now.
    if (
      !found ||
      !this.current(call) ||
      call.connection !== connection ||
      call.heardSpeech
    )
      return
    if (muted() || call.mutes !== mutes) return
    console.warn("Voice: nothing heard yet", found)
    const hint = hearingHint(found)
    if (hint) this.update(call, { hint })
  }

  /** V16: end the call, whatever it is doing. */
  end(): void {
    const call = this.call
    this.generation++
    this.call = null
    if (call) this.release(call)
    this.set(idle)
  }

  /**
   * A pane shows `sessionId`'s conversation while the answer is held. A call
   * outlives the panes that show its conversation: the person may read
   * another chat while they talk, and the call's switches then float on the
   * pill (`chatShown`). The call ends when it is ended, or when its
   * conversation is gone (V16).
   */
  show(sessionId: string): () => void {
    this.shown.set(sessionId, (this.shown.get(sessionId) ?? 0) + 1)
    this.shownChanged()
    let held = true
    return () => {
      if (!held) return
      held = false
      const left = (this.shown.get(sessionId) ?? 1) - 1
      if (left > 0) this.shown.set(sessionId, left)
      else this.shown.delete(sessionId)
      this.shownChanged()
    }
  }

  /**
   * Whether a pane shows the conversation the call talks to; false with no
   * call. As the panes last settled: a conversation moved between panes is
   * shown throughout, whoever asks in between.
   */
  chatShown(): boolean {
    return this.shownTold
  }

  /** `chatShown` as the panes stand this instant. */
  private shownNow(): boolean {
    const sessionId = this.state.sessionId
    return sessionId !== null && this.shown.has(sessionId)
  }

  /**
   * Tells the listeners that what the panes show may have changed, once
   * they have settled: a pane that swaps one conversation for another lets
   * the first go and takes the second in the same breath, and a
   * conversation moved between panes is never off screen in between.
   */
  private shownChanged(): void {
    if (this.shownSettling) return
    this.shownSettling = true
    queueMicrotask(() => {
      this.shownSettling = false
      const shown = this.shownNow()
      if (shown === this.shownTold) return
      this.shownTold = shown
      for (const listener of [...this.listeners]) listener()
    })
  }

  /** Puts a failed or dropped call's notice away. */
  dismiss(): void {
    if (this.state.phase === "failed" || this.state.phase === "dropped") this.set(idle)
  }

  /** V15 */
  setMicrophone(on: boolean): void {
    const connection = this.call?.connection
    connection?.setMicrophone(on)
    // Half-heard speech from before the mute is not sent later.
    if (!on) connection?.send({ type: "input_audio_buffer.clear" })
    const call = this.call
    // V18: what a check found is stale once the microphone changes.
    if (call) {
      call.mutes++
      if (on && !call.heardSpeech && call.connection) this.scheduleHearingCheck(call)
    }
    this.set({ ...this.state, microphoneOn: on, hint: null })
  }

  /** V15 */
  setSpeaker(on: boolean): void {
    this.call?.connection?.setSpeaker(on)
    this.set({ ...this.state, speakerOn: on })
  }

  private current(call: Call): boolean {
    return this.call === call && call.generation === this.generation
  }

  private release(call: Call): void {
    call.abort.abort()
    call.stopWatching?.()
    call.stopWatching = null
    for (const handle of call.timers) this.dependencies.timers.clearTimeout(handle)
    call.timers.clear()
    for (const wake of call.waiters) wake()
    call.waiters.clear()
    call.connection?.close()
    call.connection = null
  }

  private fail(notice: string, fix: VoiceFix | null = null): void {
    const call = this.call
    if (call) this.release(call)
    this.call = null
    this.set({
      ...idle,
      phase: "failed",
      notice,
      fix,
      sessionId: call?.sessionId ?? null,
      askId: call?.decision?.askId ?? null,
    })
  }

  private set(next: VoiceSnapshot): void {
    this.state = next
    this.shownTold = this.shownNow()
    for (const listener of [...this.listeners]) listener()
  }

  /** The phase an open call is in, from what it is doing. */
  private update(call: Call, change: Partial<VoiceSnapshot> = {}): void {
    if (!this.current(call)) return
    const phase = call.paused
      ? "paused"
      : !call.connection
        ? "connecting"
        : call.responding
          ? "speaking"
          : call.sending > 0 || call.waiting.length > 0 || call.reading > 0
            ? "working"
            : "listening"
    this.set({ ...this.state, ...change, phase, sessionId: call.sessionId })
  }

  private heardEvent(call: Call, event: RealtimeEvent): void {
    const item = typeof event.item_id === "string" ? event.item_id : null
    switch (event.type) {
      case "input_audio_buffer.speech_started":
        call.heardSpeech = true
        this.update(call, { hearing: "", hint: null })
        return
      case "input_audio_buffer.committed":
        if (item) this.committed(call, item)
        return
      case "conversation.item.input_audio_transcription.delta":
        if (typeof event.delta === "string")
          this.update(call, { hearing: this.state.hearing + event.delta })
        return
      case "conversation.item.input_audio_transcription.completed":
      case "conversation.item.input_audio_transcription.failed":
        // A transcript that failed is written down as nothing heard, so a
        // send waiting on it goes on at once (V9).
        if (!item) return
        this.committed(call, item).text =
          typeof event.transcript === "string" ? event.transcript : ""
        if (typeof event.transcript === "string")
          this.remember(call, "Person", event.transcript)
        for (const wake of [...call.waiters]) wake()
        this.update(call, { hearing: "" })
        return
      case "response.created":
        // Which request a response answers is not said: the provider starts
        // its own after the person speaks. Ours stays awaited until a
        // response is done; a refusal of it comes before that.
        call.responding = true
        this.update(call, { saying: "" })
        return
      case "response.output_audio_transcript.delta":
        if (typeof event.delta === "string")
          this.update(call, { saying: this.state.saying + event.delta })
        return
      case "response.done":
        this.remember(call, "Voice", this.state.saying)
        call.responding = false
        call.awaitingCreated = null
        if (call.toldDecided && !call.responseQueued) {
          this.end()
          return
        }
        // A tool is called only by a response that completed: one the
        // person talked over is cancelled, and so is what it asked for.
        for (const tool of completedCalls(event))
          void this.toolCalled(call, tool.name, tool.callId, tool.arguments)
        this.next(call)
        return
      case "error":
        this.refused(call, event)
        return
    }
  }

  /**
   * A line of what was said: kept for a resume, and shown to the person in
   * the call's transcript.
   */
  private remember(call: Call, who: "Person" | "Voice", said: string): void {
    const whole = said.replace(/\s+/g, " ").trim()
    if (!whole) return
    call.recap.push(`${who}: ${whole.slice(0, RECAP_LINE_CHARS)}`)
    if (call.recap.length > RECAP_LINES)
      call.recap.splice(0, call.recap.length - RECAP_LINES)
    const line: VoiceLine = { who: who === "Person" ? "person" : "voice", text: whole }
    this.update(call, {
      transcript: [...this.state.transcript, line].slice(-TRANSCRIPT_LINES),
    })
  }

  /** The user item `item`, committed in order the first time it is named. */
  private committed(call: Call, item: string): Heard {
    const known = call.heard.get(item)
    if (known) return known
    const heard: Heard = { text: null, sent: false }
    call.order.push(item)
    call.heard.set(item, heard)
    return heard
  }

  private async toolCalled(
    call: Call,
    name: string,
    callId: string,
    given: Record<string, unknown>,
  ): Promise<void> {
    // The connection that asked: its call id means nothing to a later one.
    const asked = call.connection
    let outcome: string
    if (call.decision) outcome = await this.decisionTool(call, call.decision, name, given)
    else
      switch (name) {
        case VoiceToolName.SendToAgent:
          outcome = await this.sendHeard(call)
          break
        case VoiceToolName.StopAgent:
          // V13: what is still queued is withdrawn; what is already on its
          // way is waited out, so the stop lands after it.
          call.stops++
          await call.dispatching
          if (!this.current(call)) return
          outcome = (await call.conversation.stop()) ? "stopped" : "nothing_running"
          break
        default:
          outcome = "unknown_tool"
      }
    // DVOICE-004: ended, or paused since: the answer has no one to go to.
    // What the tool did stands, and a resume hands over what it led to.
    if (!this.current(call) || call.connection !== asked || call.toldDecided) return
    call.connection?.send({
      type: "conversation.item.create",
      item: { type: "function_call_output", call_id: callId, output: outcome },
    })
    this.respond(call)
  }

  /**
   * A decision call's tools: a read through the call's grant, or a pick
   * that fills the person's answer. Neither reaches the agent.
   */
  private async decisionTool(
    call: Call,
    decision: VoiceDecision,
    name: string,
    given: Record<string, unknown>,
  ): Promise<string> {
    if (name === VoiceToolName.PickChoice) {
      const pick = pickOf(given)
      if (!pick) return "no_such_choice"
      return decision.pick(pick)
    }
    const tool = readToolOf(name)
    if (!tool || call.grantId === null) return "unknown_tool"
    const asked = call.connection
    call.reading++
    this.update(call)
    try {
      const answer = await this.dependencies.gateway.read(
        call.grantId,
        tool,
        readArgumentsOf(given),
      )
      if (answer.kind === "refused") return answer.sentence
      return answer.more && PAGED.has(tool)
        ? `${answer.text}\n(More follows: read again with a larger offset.)`
        : answer.text
    } finally {
      if (call.connection === asked) {
        call.reading--
        this.update(call)
      }
    }
  }

  /** V8–V10: send what was heard and not yet sent, in the person's words. */
  private async sendHeard(call: Call): Promise<ToolOutcome> {
    // Only what was committed before the call: later speech is a later request.
    const covered = call.order
      .map((item) => this.committed(call, item))
      .filter((heard) => !heard.sent)
    for (const heard of covered) heard.sent = true
    call.pending++
    const stops = call.stops
    // Sends go in the order they were asked for (V8).
    const before = call.sends
    let settled = () => {}
    call.sends = new Promise((resolve) => (settled = resolve))
    try {
      await before
      return await this.sendCovered(call, covered, stops)
    } finally {
      settled()
    }
  }

  private async sendCovered(
    call: Call,
    covered: readonly Heard[],
    stops: number,
  ): Promise<ToolOutcome> {
    const written = () => covered.every((heard) => heard.text !== null)
    if (!written()) await this.waitFor(call, written)
    if (!this.current(call)) return "not_sent"
    const text = covered
      .map((heard) => tidy(heard.text ?? ""))
      .filter((part) => part !== "")
      .join(" ")
    const withdrawn = call.stops !== stops
    if (text === "" || withdrawn) {
      call.pending--
      // A reply held back for this send can go now.
      this.replied(call)
      this.update(call)
      return withdrawn ? "not_sent" : "nothing_heard"
    }
    call.sending++
    this.update(call)
    const sending = call.conversation.send(text)
    call.dispatching = sending.catch(() => {})
    const { result, turn } = await sending
    call.dispatching = null
    if (!this.current(call)) return result
    call.sending--
    call.pending--
    // A message that did not go, or may not have, is not waited on: its
    // answer, if any, is on screen. The voice is told which it was.
    if (result === "sent") call.waiting.push(turn)
    // The turn may have ended already, before the send was answered.
    this.replied(call)
    this.update(call)
    return result
  }

  /** Until `done` holds, the call ends, or `TRANSCRIPT_WAIT_MS` passes. */
  private waitFor(call: Call, done: () => boolean): Promise<void> {
    return new Promise((resolve) => {
      const finish = () => {
        call.waiters.delete(check)
        call.timers.delete(handle)
        this.dependencies.timers.clearTimeout(handle)
        resolve()
      }
      const check = () => {
        if (done() || !this.current(call)) finish()
      }
      const handle = this.dependencies.timers.setTimeout(finish, TRANSCRIPT_WAIT_MS)
      call.timers.add(handle)
      call.waiters.add(check)
    })
  }

  /**
   * V11, V12: once every turn the voice started has ended (and no send is
   * still on its way), what they said is handed to the voice, once.
   */
  private replied(call: Call): void {
    if (call.waiting.length === 0) return
    // Looked at whatever the call is doing, so a turn seen open while paused
    // still counts as ended once it leaves the window.
    for (const turn of call.waiting) {
      if (call.ends.has(turn)) continue
      const state = call.conversation.turnState(turn)
      if (state.kind === "ended") call.ends.set(turn, state.reply)
      else if (state.kind === "open") call.seen.add(turn)
      // Shown before and gone now: it ended past what the window holds.
      else if (call.seen.has(turn)) call.ends.set(turn, { text: "", ended: "finished" })
    }
    if (call.pending > 0 || call.waiting.some((turn) => !call.ends.has(turn))) return
    // Kept while paused, and while a resume still connects: handed over
    // once there is a connection to hand it to.
    if (call.paused || !call.connection) return
    const ends = call.waiting.map((turn) => call.ends.get(turn))
    call.waiting.length = 0
    call.ends.clear()
    call.seen.clear()
    const reply: AgentReply = {
      text: ends
        .map((end) => end?.text.trim() ?? "")
        .filter((text) => text !== "")
        .join("\n\n"),
      ended: ends.at(-1)?.ended ?? "finished",
    }
    const text = reply.text.slice(0, MAX_REPLY_CHARS)
    const said =
      reply.ended === "finished"
        ? `Agent reply:\n${text || "(The agent finished without saying anything.)"}`
        : `Agent reply: the agent's turn ${reply.ended === "stopped" ? "was stopped" : "failed"}.${text ? `\n${text}` : ""}`
    this.tell(call, said)
    this.respond(call)
    this.update(call)
  }

  /** Context the voice reads and does not answer by itself. */
  private tell(call: Call, text: string): void {
    call.connection?.send({
      type: "conversation.item.create",
      item: { type: "message", role: "system", content: [{ type: "input_text", text }] },
    })
  }

  /** V14: one response at a time; asked again once the one speaking is done. */
  private respond(call: Call): void {
    // Paused, there is no one to ask; a resume hands over what is due.
    if (!call.connection) return
    if (call.responding) {
      call.responseQueued = true
      return
    }
    call.responding = true
    const eventId = `voice_response_${++call.responses}`
    call.awaitingCreated = eventId
    call.connection?.send({ type: "response.create", event_id: eventId })
    this.update(call)
  }

  /**
   * The provider refused something. Only a refusal of the `response.create`
   * still waiting changes anything: refused because the provider is already
   * answering (it starts a response itself after the person speaks), it is
   * asked again once that one is done; refused otherwise, the voice is free.
   */
  private refused(call: Call, event: RealtimeEvent): void {
    const error = event.error as { code?: unknown; event_id?: unknown } | undefined
    console.warn("The voice call reported an error", error)
    if (!call.awaitingCreated || error?.event_id !== call.awaitingCreated) return
    call.awaitingCreated = null
    if (error.code === "conversation_already_has_active_response") {
      call.responseQueued = true
      return
    }
    call.responding = false
    this.next(call)
  }

  /** The voice is free: the response it held back, if any, is asked for. */
  private next(call: Call): void {
    if (call.responseQueued) {
      call.responseQueued = false
      this.respond(call)
    }
    this.update(call)
  }
}

/** One function call a completed response asked for, with its arguments as an object. */
interface FunctionCall {
  readonly name: string
  readonly callId: string
  readonly arguments: Record<string, unknown>
}

/** The function calls a `response.done` carries, when the response completed. */
function completedCalls(event: RealtimeEvent): FunctionCall[] {
  const response = event.response as { status?: unknown; output?: unknown } | undefined
  if (response?.status !== "completed" || !Array.isArray(response.output)) return []
  return response.output.flatMap((item: unknown) => {
    const call = item as {
      type?: unknown
      name?: unknown
      call_id?: unknown
      arguments?: unknown
    }
    return call.type === "function_call" && typeof call.call_id === "string"
      ? [
          {
            name: typeof call.name === "string" ? call.name : "",
            callId: call.call_id,
            arguments: argumentsOf(call.arguments),
          },
        ]
      : []
  })
}

/** A function call's arguments, which the provider sends as JSON text; {} when they are not an object. */
function argumentsOf(raw: unknown): Record<string, unknown> {
  if (typeof raw !== "string" || raw === "") return {}
  try {
    const value: unknown = JSON.parse(raw)
    return typeof value === "object" && value !== null && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : {}
  } catch {
    return {}
  }
}

const readTools = new Set<string>(Object.values(VoiceReadTool))
/** The reads that take an offset, so a cut answer can be read on from where it stopped. */
const PAGED = new Set<VoiceReadTool>([
  VoiceReadTool.ReadChat,
  VoiceReadTool.ReadChange,
  VoiceReadTool.ReadFile,
])

function readToolOf(name: string): VoiceReadTool | null {
  return readTools.has(name) ? (name as VoiceReadTool) : null
}

/** The fields a read names, each kept only in the shape the gateway takes. */
function readArgumentsOf(given: Record<string, unknown>): VoiceReadArguments {
  const { path, offset, query } = given
  return {
    ...(typeof path === "string" ? { path } : {}),
    ...(typeof offset === "number" && Number.isSafeInteger(offset) && offset >= 0
      ? { offset }
      : {}),
    ...(typeof query === "string" ? { query } : {}),
  }
}

/** What `pick_choice` asked to fill in: a choice's number from 1, or the person's own words. */
function pickOf(given: Record<string, unknown>): VoicePick | null {
  const { choice, text } = given
  if (typeof choice === "number" && Number.isSafeInteger(choice) && choice >= 1)
    return { choice }
  if (typeof text === "string" && text.trim() !== "") return { own: text.trim() }
  return null
}
