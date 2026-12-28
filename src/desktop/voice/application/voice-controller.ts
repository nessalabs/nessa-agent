import {
  VoicePlace,
  VoiceReadTool,
  VoiceToolName,
  type VoiceReadArguments,
} from "@nessa/client/internal"
import type { CallAct, CallActAnswer } from "../../workspace/model/decisions-call"
import { transcriptLinesKept, type VoicePhase } from "../model/phase"
import { tidy } from "../model/tidy"
import {
  TransportRefused,
  VoiceCallUnknown,
  VoiceStartRefused,
  type VoiceFix,
  type AgentReply,
  type CallCheck,
  type RealtimeConnection,
  type RealtimeEvent,
  type RealtimeTransports,
  type VoiceConversation,
  type VoiceConversations,
  type VoiceDecisionsSession,
  type VoiceGateway,
  type VoiceTimers,
  type VoiceWindow,
} from "./ports"

export const TRANSCRIPT_WAIT_MS = 5_000
export const END_WAIT_MS = 10_000
export const ENDING = "Ending the call…"
export const MAX_REPLY_CHARS = 8_000
export const RECAP_LINES = 24
export const RECAP_LINE_CHARS = 600
export const CALL_LEASE_MS = 30_000
export const CALL_LEASE_RENEW_MS = 10_000
export const CALL_LEASE_RETRY_MS = 2_000
export const RESUMED =
  "The person paused this call and has now resumed it. Carry on from where it was; do not greet them again. What was said in the call before the pause:"

export type { VoicePhase }

export interface VoiceLine {
  readonly who: "person" | "voice"
  readonly text: string
}

export interface VoiceSnapshot {
  readonly phase: VoicePhase
  readonly sessionId: string | null
  readonly decisionsCall: boolean
  readonly hearing: string
  readonly saying: string
  readonly transcript: readonly VoiceLine[]
  readonly microphoneOn: boolean
  readonly speakerOn: boolean
  readonly notice: string | null
  readonly hint: string | null
  readonly fix: VoiceFix | null
}

export type ToolOutcome =
  | "sent"
  | "not_sent"
  | "unknown"
  | "nothing_heard"
  | "stopped"
  | "nothing_running"
  | "unknown_tool"

const idle: VoiceSnapshot = {
  phase: "idle",
  sessionId: null,
  decisionsCall: false,
  hearing: "",
  saying: "",
  transcript: [],
  microphoneOn: true,
  speakerOn: true,
  notice: null,
  hint: null,
  fix: null,
}

export const HEARING_CHECK_MS = 12_000

export function hearingHint(found: CallCheck): string | null {
  if (!found.answered) return "OpenAI isn’t answering this call. End it and try again."
  if (found.microphoneLive === false)
    return "The system stopped giving Nessa the microphone. Check that no other app took it, then end the call and try again."
  if (found.audioSent === false)
    return "Your voice isn’t being sent to OpenAI. End the call and try again."
  if (found.microphoneSound === false)
    return "No sound is coming from the microphone. Check the input in System Settings › Sound."
  return null
}

const silent = { input: 0, output: 0 } as const

interface Heard {
  text: string | null
  sent: boolean
  actedOn: boolean
}

interface Prompt {
  readonly heard: string | null
  readonly byReply: boolean
}

const BY_REPLY = { prompted_by: "agent_reply" } as const

interface Call {
  readonly generation: number
  readonly sessionId: string | null
  readonly conversation: VoiceConversation | null
  readonly decisions: VoiceDecisionsSession | null
  grantId: string | null
  leaseTimer: unknown
  leaseEnd: unknown
  awaitingReadBack: string | null
  readonly readBack: Set<string>
  reading: number
  connection: RealtimeConnection | null
  stopWatching: (() => void) | null
  readonly order: string[]
  readonly heard: Map<string, Heard>
  promptHeard: string | null
  replyTold: boolean
  readonly acting: Set<Promise<void>>
  readonly heldAnswers: Set<string>
  ending: { readonly microphoneOn: boolean } | null
  readonly waiters: Set<() => void>
  readonly timers: Set<unknown>
  abort: AbortController
  paused: boolean
  attempt: number
  readonly recap: string[]
  responding: boolean
  responseSpeech: string
  awaitingCreated: string | null
  responseQueued: boolean
  sending: number
  pending: number
  sends: Promise<void>
  stops: number
  dispatching: Promise<unknown> | null
  readonly waiting: string[]
  readonly ends: Map<string, AgentReply>
  readonly seen: Set<string>
  responses: number
  heardSpeech: boolean
  hearingCheck: unknown
  mutes: number
}

export interface VoiceControllerDependencies {
  readonly gateway: VoiceGateway
  readonly transports: RealtimeTransports
  readonly conversations: VoiceConversations
  readonly window: VoiceWindow
  readonly timers: VoiceTimers
}

const decisionsToolWords: Readonly<Record<CallActAnswer, string>> = {
  opened: "opened",
  filled: "filled",
  held: "held: sending after 4 seconds unless undone",
  undone: "undone",
  "already-sent": "That one was already sent. Want me to send a change?",
  moved: "moved",
  "easy-only":
    "Only the person sends that choice, since it is not easy to undo or needs a folder; it is on screen for them.",
  "nothing-filled": "Nothing is picked for that ask yet.",
  "nothing-held": "Nothing is currently held for that ask.",
  "no-such-choice": "no_such_choice",
  "not-by-voice": "That question needs to be answered on screen.",
  gone: "That decision is no longer waiting.",
  locked: "locked",
}

export class VoiceController {
  private state: VoiceSnapshot = idle
  private call: Call | null = null
  private generation = 0
  private readonly listeners = new Set<() => void>()
  private readonly shown = new Map<string, number>()
  private shownSettling = false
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

  async start(sessionId: string): Promise<void> {
    if (this.call) this.end()
    const call = this.makeCall(
      sessionId,
      this.dependencies.conversations(sessionId),
      null,
    )
    this.call = call
    this.set({ ...idle, phase: "connecting", sessionId, decisionsCall: false })
    await this.connect(call, false)
  }

  async startDecisions(
    session: VoiceDecisionsSession,
  ): Promise<"started" | "refused" | "unavailable"> {
    if (this.call) this.end()
    const call = this.makeCall(null, null, session)
    this.call = call
    this.set({ ...idle, phase: "connecting", sessionId: null, decisionsCall: true })
    const outcome = await this.connect(call, false)
    return outcome
  }

  answerSettled(askId: string): void {
    const call = this.call
    if (!call?.heldAnswers.delete(askId)) return
    for (const wake of [...call.waiters]) wake()
  }

  tellDecisions(text: string): void {
    const call = this.call
    if (!call || !call.decisions || call.paused || !call.connection) return
    this.tell(call, text)
  }

  private makeCall(
    sessionId: string | null,
    conversation: VoiceConversation | null,
    decisions: VoiceDecisionsSession | null,
  ): Call {
    return {
      generation: ++this.generation,
      sessionId,
      conversation,
      decisions,
      grantId: null,
      leaseTimer: null,
      leaseEnd: null,
      awaitingReadBack: null,
      readBack: new Set(),
      reading: 0,
      connection: null,
      stopWatching: null,
      order: [],
      heard: new Map(),
      promptHeard: null,
      replyTold: false,
      acting: new Set(),
      heldAnswers: new Set(),
      ending: null,
      waiters: new Set(),
      timers: new Set(),
      abort: new AbortController(),
      paused: false,
      attempt: 0,
      recap: [],
      responding: false,
      responseSpeech: "",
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
  }

  pause(): void {
    const call = this.call
    if (!call || call.paused || call.decisions) return
    call.paused = true
    const microphoneOn = call.ending?.microphoneOn ?? this.state.microphoneOn
    call.ending = null
    call.attempt++
    call.abort.abort()
    if (call.hearingCheck !== null) {
      call.timers.delete(call.hearingCheck)
      this.dependencies.timers.clearTimeout(call.hearingCheck)
      call.hearingCheck = null
    }
    call.connection?.close()
    call.connection = null
    for (const heard of call.heard.values()) if (heard.text === null) heard.text = ""
    for (const wake of [...call.waiters]) wake()
    call.responding = false
    call.responseSpeech = ""
    call.awaitingCreated = null
    call.responseQueued = false
    call.reading = 0
    this.update(call, { hearing: "", saying: "", hint: null, microphoneOn })
  }

  async resume(): Promise<void> {
    const call = this.call
    if (!call || !call.paused) return
    call.paused = false
    await this.connect(call, true)
  }

  private async connect(
    call: Call,
    resumed: boolean,
  ): Promise<"started" | "refused" | "unavailable"> {
    const attempt = ++call.attempt
    const abort = new AbortController()
    call.abort = abort
    const live = () => this.current(call) && call.attempt === attempt && !call.paused
    if (resumed) this.update(call)
    let grant
    try {
      const gateway = this.dependencies.gateway
      if (call.decisions) {
        grant = await gateway.startDecisionsCall()
      } else {
        if (call.sessionId === null) return "unavailable"
        grant = await gateway.startCall(call.sessionId)
      }
    } catch (error) {
      if (live())
        this.fail(
          error instanceof VoiceStartRefused
            ? error.sentence
            : resumed
              ? "Couldn’t resume the call."
              : "Couldn’t start the call.",
          error instanceof VoiceStartRefused ? error.fix : null,
        )
      return error instanceof VoiceStartRefused ? "refused" : "unavailable"
    }
    if (!live()) {
      if (call.decisions && grant.grantId) {
        void this.dependencies.gateway.endCall(grant.grantId).catch(() => {})
      }
      return "refused"
    }
    if (call.decisions && grant.grantId === undefined) {
      this.fail(resumed ? "Couldn’t resume the call." : "Couldn’t start the call.")
      return "unavailable"
    }
    call.grantId = grant.grantId ?? null
    if (call.decisions && call.grantId) {
      this.leaseHeld(call, call.grantId)
    }
    let connection: RealtimeConnection
    try {
      connection = await this.dependencies.transports[grant.transport].connect(
        grant,
        abort.signal,
      )
    } catch (error) {
      if (live()) {
        if (call.decisions && call.grantId) {
          const id = call.grantId
          call.grantId = null
          void this.dependencies.gateway.endCall(id).catch(() => {})
        }
        this.fail(
          error instanceof TransportRefused
            ? error.sentence
            : resumed
              ? "Couldn’t resume the call."
              : "Couldn’t connect the call.",
        )
      }
      return "unavailable"
    }
    if (!live()) {
      connection.close()
      if (call.decisions && call.grantId) {
        const id = call.grantId
        call.grantId = null
        void this.dependencies.gateway.endCall(id).catch(() => {})
      }
      return "refused"
    }
    call.connection = connection
    call.heardSpeech = false
    connection.onEvent((event) => {
      if (this.current(call) && call.connection === connection)
        this.heardEvent(call, event)
    })
    connection.onClosed(() => {
      if (!this.current(call) || call.connection !== connection) return
      this.release(call)
      this.call = null
      this.set({
        ...idle,
        phase: "dropped",
        notice: "The call dropped.",
        sessionId: call.sessionId,
        decisionsCall: call.decisions !== null,
      })
    })
    connection.setMicrophone(this.state.microphoneOn)
    connection.setSpeaker(this.state.speakerOn)
    if (resumed) this.update(call, { hint: null })
    const context = call.conversation ? call.conversation.recentTurns().trim() : ""
    if (context) this.tell(call, `Chat so far:\n${context}`)
    if (resumed && call.recap.length > 0)
      this.tell(call, `${RESUMED}\n${call.recap.join("\n")}`)
    if (call.conversation) {
      call.stopWatching ??= call.conversation.onChange(() => {
        if (this.current(call)) this.replied(call)
      })
    }
    this.update(call)
    this.scheduleHearingCheck(call)
    if (call.decisions) this.respond(call)
    if (resumed) this.replied(call)
    return "started"
  }

  private holdsLease(call: Call, grantId: string): boolean {
    return this.current(call) && call.grantId === grantId
  }

  private leaseHeld(call: Call, grantId: string): void {
    this.cancel(call, call.leaseEnd)
    call.leaseEnd = this.after(call, CALL_LEASE_MS, () => {
      if (this.holdsLease(call, grantId)) this.leaseLost(call)
    })
    this.scheduleLeaseRenewal(call, grantId, CALL_LEASE_RENEW_MS)
  }

  private leaseLost(call: Call): void {
    this.release(call)
    this.call = null
    this.set({
      ...idle,
      phase: "dropped",
      notice: "The call timed out.",
      sessionId: call.sessionId,
      decisionsCall: call.decisions !== null,
    })
  }

  private scheduleLeaseRenewal(call: Call, grantId: string, wait: number): void {
    this.cancel(call, call.leaseTimer)
    call.leaseTimer = this.after(call, wait, () => {
      if (!this.holdsLease(call, grantId)) return
      void this.dependencies.gateway.renewCall(grantId).then(
        () => {
          if (this.holdsLease(call, grantId)) this.leaseHeld(call, grantId)
        },
        (error: unknown) => {
          if (!this.holdsLease(call, grantId)) return
          if (error instanceof VoiceCallUnknown) {
            call.grantId = null
            this.leaseLost(call)
          } else this.scheduleLeaseRenewal(call, grantId, CALL_LEASE_RETRY_MS)
        },
      )
    })
  }

  private after(call: Call, ms: number, run: () => void): unknown {
    const handle = this.dependencies.timers.setTimeout(() => {
      call.timers.delete(handle)
      run()
    }, ms)
    call.timers.add(handle)
    return handle
  }

  private cancel(call: Call, handle: unknown): void {
    if (handle === null) return
    call.timers.delete(handle)
    this.dependencies.timers.clearTimeout(handle)
  }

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

  private async checkHearing(call: Call): Promise<void> {
    const connection = call.connection
    const muted = () => !this.state.microphoneOn
    if (!this.current(call) || !connection || call.heardSpeech || muted()) return
    const mutes = call.mutes
    const found = await connection.check().catch(() => null)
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

  end(): void {
    const call = this.call
    this.generation++
    this.call = null
    if (call) this.release(call)
    this.set(idle)
  }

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

  chatShown(): boolean {
    return this.shownTold
  }

  private shownNow(): boolean {
    const sessionId = this.state.sessionId
    return sessionId !== null && this.shown.has(sessionId)
  }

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

  dismiss(): void {
    if (this.state.phase === "failed" || this.state.phase === "dropped") this.set(idle)
  }

  setMicrophone(on: boolean): void {
    const connection = this.call?.connection
    connection?.setMicrophone(on)
    if (!on) connection?.send({ type: "input_audio_buffer.clear" })
    const call = this.call
    if (call) {
      call.mutes++
      if (on && !call.heardSpeech && call.connection) this.scheduleHearingCheck(call)
    }
    this.set({ ...this.state, microphoneOn: on, hint: null })
    if (call?.ending && on) {
      call.ending = null
      this.next(call)
    }
  }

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
    if (call.decisions && call.grantId !== null) {
      const grantId = call.grantId
      call.grantId = null
      void this.dependencies.gateway.endCall(grantId).catch(() => {})
    }
    call.leaseTimer = null
    call.leaseEnd = null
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
      decisionsCall: call?.decisions !== null && call !== null,
    })
  }

  private set(next: VoiceSnapshot): void {
    this.state = next
    this.shownTold = this.shownNow()
    for (const listener of [...this.listeners]) listener()
  }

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
    this.set({
      ...this.state,
      ...change,
      phase,
      sessionId: call.sessionId,
      decisionsCall: call.decisions !== null,
    })
  }

  private heardEvent(call: Call, event: RealtimeEvent): void {
    const item = typeof event.item_id === "string" ? event.item_id : null
    switch (event.type) {
      case "input_audio_buffer.speech_started":
        call.heardSpeech = true
        this.update(call, { hearing: "", hint: null })
        return
      case "input_audio_buffer.committed":
        if (!item) return
        this.committed(call, item)
        call.replyTold = false
        return
      case "conversation.item.input_audio_transcription.delta":
        if (typeof event.delta === "string")
          this.update(call, { hearing: this.state.hearing + event.delta })
        return
      case "conversation.item.input_audio_transcription.completed":
      case "conversation.item.input_audio_transcription.failed":
        if (!item) return
        this.committed(call, item).text =
          typeof event.transcript === "string" ? event.transcript : ""
        if (typeof event.transcript === "string")
          this.remember(call, "Person", event.transcript)
        for (const wake of [...call.waiters]) wake()
        this.update(call, { hearing: "" })
        return
      case "response.created":
        call.promptHeard = call.order.at(-1) ?? null
        call.responding = true
        call.responseSpeech = ""
        this.update(call, { saying: "" })
        return
      case "response.output_audio_transcript.delta":
        if (typeof event.delta === "string") {
          call.responseSpeech += event.delta
          this.update(call, { saying: this.state.saying + event.delta })
        }
        return
      case "response.done": {
        const spoken = call.responseSpeech
        call.responseSpeech = ""
        this.remember(call, "Voice", spoken, responseCompleted(event))
        call.responding = false
        call.awaitingCreated = null
        const tools = completedCalls(event)
        const prompt = { heard: call.promptHeard, byReply: promptedByReply(event) }
        if (prompt.byReply && tools.length > 0) call.replyTold = true
        for (const tool of tools)
          if (tool.name !== VoiceToolName.EndCall) this.act(call, tool, prompt)
        if (tools.some((tool) => tool.name === VoiceToolName.EndCall)) {
          void this.endWhenDone(call)
          return
        }
        this.next(call)
        return
      }
      case "error":
        this.refused(call, event)
        return
    }
  }

  private remember(
    call: Call,
    who: "Person" | "Voice",
    said: string,
    completed = true,
  ): void {
    const whole = said.replace(/\s+/g, " ").trim()
    if (!whole) return
    if (who === "Voice" && completed && call.awaitingReadBack !== null) {
      call.readBack.add(call.awaitingReadBack)
      call.awaitingReadBack = null
    }
    call.recap.push(`${who}: ${whole.slice(0, RECAP_LINE_CHARS)}`)
    if (call.recap.length > RECAP_LINES)
      call.recap.splice(0, call.recap.length - RECAP_LINES)
    const line: VoiceLine = { who: who === "Person" ? "person" : "voice", text: whole }
    this.update(call, {
      transcript: [...this.state.transcript, line].slice(-transcriptLinesKept),
    })
  }

  private committed(call: Call, item: string): Heard {
    const known = call.heard.get(item)
    if (known) return known
    const heard: Heard = { text: null, sent: false, actedOn: false }
    call.order.push(item)
    call.heard.set(item, heard)
    return heard
  }

  private act(call: Call, tool: FunctionCall, prompt: Prompt): void {
    const acted = this.toolCalled(call, tool, prompt).finally(() => {
      call.acting.delete(acted)
      for (const wake of [...call.waiters]) wake()
    })
    call.acting.add(acted)
  }

  private async endWhenDone(call: Call): Promise<void> {
    if (call.ending) return
    const connection = call.connection
    const ending = { microphoneOn: this.state.microphoneOn }
    call.ending = ending
    this.setMicrophone(false)
    this.update(call, { hint: ENDING })
    const settled = () => call.acting.size === 0 && call.heldAnswers.size === 0
    if (!settled()) await this.waitFor(call, settled, END_WAIT_MS)
    if (this.current(call) && call.connection === connection && call.ending === ending)
      this.end()
  }

  private async windowTool(
    call: Call,
    name: string,
    given: Record<string, unknown>,
    prompt: Prompt,
  ): Promise<string> {
    const text = (value: unknown) => (typeof value === "string" ? value.trim() : "")
    let outcome: string
    if (name === VoiceToolName.OpenBrowserTab) {
      if (prompt.byReply) return "Open a page only when the person asks for it."
      outcome = this.dependencies.window.openBrowserTab(text(given.address))
    } else {
      const place = placeOf(given.place)
      if (!place) return "no_such_place"
      outcome = await this.dependencies.window.openPlace(place, text(given.about))
    }
    const heard = prompt.heard === null ? undefined : call.heard.get(prompt.heard)
    if (heard && outcome === "opened") heard.actedOn = true
    return outcome
  }

  private async toolCalled(
    call: Call,
    { name, callId, arguments: given }: FunctionCall,
    prompt: Prompt,
  ): Promise<void> {
    const asked = call.connection
    let outcome: string
    if (call.decisions) {
      outcome = await this.decisionsTool(call, call.decisions, name, given)
    } else if (call.conversation) {
      switch (name) {
        case VoiceToolName.SendToAgent:
          outcome = await this.sendHeard(call, call.conversation, prompt)
          break
        case VoiceToolName.StopAgent:
          call.stops++
          await call.dispatching
          if (!this.current(call)) return
          outcome = (await call.conversation.stop()) ? "stopped" : "nothing_running"
          break
        case VoiceToolName.OpenBrowserTab:
        case VoiceToolName.OpenPlace:
          outcome = await this.windowTool(call, name, given, prompt)
          break
        default:
          outcome = "unknown_tool"
      }
    } else {
      outcome = "unknown_tool"
    }
    if (!this.current(call) || call.connection !== asked) return
    call.connection?.send({
      type: "conversation.item.create",
      item: { type: "function_call_output", call_id: callId, output: outcome },
    })
    this.respond(call)
  }

  private async decisionsTool(
    call: Call,
    decisions: VoiceDecisionsSession,
    name: string,
    given: Record<string, unknown>,
  ): Promise<string> {
    const askId =
      typeof given.askId === "string" && given.askId.length > 0 ? given.askId : null
    if (!askId) return "missing_ask_id"
    const clearAsk = (id: string) => {
      call.readBack.delete(id)
      if (call.awaitingReadBack === id) call.awaitingReadBack = null
    }
    const runAct = (act: CallAct) => decisionsToolWords[decisions.act(act)]
    switch (name) {
      case VoiceToolName.OpenDecision:
        if (call.awaitingReadBack !== askId) call.awaitingReadBack = null
        return runAct({ kind: "open", askId })
      case VoiceToolName.PickChoice: {
        const pick = pickOf(given)
        if (!pick) return "no_such_choice"
        const answer =
          "choice" in pick
            ? decisions.act({
                kind: "fill",
                askId,
                choice: pick.choice - 1,
                ...(pick.note ? { note: pick.note } : {}),
              })
            : decisions.act({ kind: "fill-own", askId, text: pick.own })
        if (answer === "filled") {
          clearAsk(askId)
          if ("choice" in pick) call.awaitingReadBack = askId
        }
        return decisionsToolWords[answer]
      }
      case VoiceToolName.Decide: {
        if (!call.readBack.has(askId)) {
          return "Read the choice back to the person before sending."
        }
        const answer = decisions.act({
          kind: "send",
          askId,
          ...(call.grantId === null ? {} : { grantId: call.grantId }),
        })
        if (answer === "held") {
          clearAsk(askId)
          call.heldAnswers.add(askId)
        }
        return decisionsToolWords[answer]
      }
      case VoiceToolName.Undo: {
        clearAsk(askId)
        const answer = decisions.act({ kind: "undo", askId })
        if (answer === "undone") call.heldAnswers.delete(askId)
        return decisionsToolWords[answer]
      }
      case VoiceToolName.Later:
        clearAsk(askId)
        return runAct({ kind: "later", askId })
      case VoiceToolName.Rethink: {
        const reason = typeof given.reason === "string" ? given.reason.trim() : ""
        if (!reason) return "missing_reason"
        clearAsk(askId)
        return runAct({ kind: "rethink", askId, reason })
      }
      default: {
        const tool = readToolOf(name)
        if (!tool || call.grantId === null) return "unknown_tool"
        const asked = call.connection
        call.reading++
        this.update(call)
        try {
          const answer = await this.dependencies.gateway.read(
            call.grantId,
            askId,
            tool,
            readArgumentsOf(given),
          )
          if (answer.kind === "refused") return answer.sentence
          return answer.next === undefined
            ? answer.text
            : `${answer.text}\n(More follows: read on with offset ${answer.next}.)`
        } finally {
          if (call.connection === asked) {
            call.reading--
            this.update(call)
          }
        }
      }
    }
  }

  private async sendHeard(
    call: Call,
    conversation: VoiceConversation,
    prompt: Prompt,
  ): Promise<ToolOutcome> {
    const unsent = call.order
      .map((item) => this.committed(call, item))
      .filter((heard) => !heard.sent)
    const asked = prompt.heard === null ? undefined : call.heard.get(prompt.heard)
    const forAgent = unsent.filter((heard) => !heard.actedOn || heard === asked)
    const covered = forAgent.length > 0 ? forAgent : unsent
    for (const heard of unsent) heard.sent = true
    call.pending++
    const stops = call.stops
    const before = call.sends
    let settled = () => {}
    call.sends = new Promise((resolve) => (settled = resolve))
    try {
      await before
      return await this.sendCovered(call, conversation, covered, stops)
    } finally {
      settled()
    }
  }

  private async sendCovered(
    call: Call,
    conversation: VoiceConversation,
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
      this.replied(call)
      this.update(call)
      return withdrawn ? "not_sent" : "nothing_heard"
    }
    call.sending++
    this.update(call)
    const sending = conversation.send(text)
    call.dispatching = sending.catch(() => {})
    const { result, turn } = await sending
    call.dispatching = null
    if (!this.current(call)) return result
    call.sending--
    call.pending--
    if (result === "sent") call.waiting.push(turn)
    this.replied(call)
    this.update(call)
    return result
  }

  private waitFor(
    call: Call,
    done: () => boolean,
    ms = TRANSCRIPT_WAIT_MS,
  ): Promise<void> {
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
      const handle = this.dependencies.timers.setTimeout(finish, ms)
      call.timers.add(handle)
      call.waiters.add(check)
    })
  }

  private replied(call: Call): void {
    const conversation = call.conversation
    if (!conversation || call.waiting.length === 0) return
    for (const turn of call.waiting) {
      if (call.ends.has(turn)) continue
      const state = conversation.turnState(turn)
      if (state.kind === "ended") call.ends.set(turn, state.reply)
      else if (state.kind === "open") call.seen.add(turn)
      else if (call.seen.has(turn)) call.ends.set(turn, { text: "", ended: "finished" })
    }
    if (call.pending > 0 || call.waiting.some((turn) => !call.ends.has(turn))) return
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
    call.replyTold = true
    this.respond(call)
    this.update(call)
  }

  private tell(call: Call, text: string): void {
    call.connection?.send({
      type: "conversation.item.create",
      item: { type: "message", role: "system", content: [{ type: "input_text", text }] },
    })
  }

  private respond(call: Call): void {
    if (!call.connection) return
    if (call.responding) {
      call.responseQueued = true
      return
    }
    call.responding = true
    const eventId = `voice_response_${++call.responses}`
    call.awaitingCreated = eventId
    call.connection?.send({
      type: "response.create",
      event_id: eventId,
      ...(call.replyTold ? { response: { metadata: BY_REPLY } } : {}),
    })
    this.update(call)
  }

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

  private next(call: Call): void {
    if (call.responseQueued) {
      call.responseQueued = false
      this.respond(call)
    }
    this.update(call)
  }
}

interface FunctionCall {
  readonly name: string
  readonly callId: string
  readonly arguments: Record<string, unknown>
}

function responseCompleted(event: RealtimeEvent): boolean {
  const response = event.response as { status?: unknown } | undefined
  return response?.status === "completed"
}

function promptedByReply(event: RealtimeEvent): boolean {
  const response = event.response as
    { metadata?: { prompted_by?: unknown } | null } | undefined
  return response?.metadata?.prompted_by === BY_REPLY.prompted_by
}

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

const readTools: ReadonlySet<string> = new Set(Object.values(VoiceReadTool))

function readToolOf(name: string): VoiceReadTool | null {
  return readTools.has(name) ? (name as VoiceReadTool) : null
}

const places: ReadonlySet<string> = new Set(Object.values(VoicePlace))

function placeOf(given: unknown): VoicePlace | null {
  return typeof given === "string" && places.has(given) ? (given as VoicePlace) : null
}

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

type VoicePick =
  { readonly choice: number; readonly note?: string } | { readonly own: string }

function pickOf(given: Record<string, unknown>): VoicePick | null {
  const { choice, text, note } = given
  if (typeof choice === "number" && Number.isSafeInteger(choice) && choice >= 1) {
    const trimmed = typeof note === "string" ? note.trim() : ""
    return trimmed ? { choice, note: trimmed } : { choice }
  }
  if (typeof text === "string" && text.trim() !== "") return { own: text.trim() }
  return null
}
