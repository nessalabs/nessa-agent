import { describe, expect, it, vi } from "vitest"
import type { VoiceCall } from "@nessa/client/internal"
import {
  TransportRefused,
  VoiceCallUnknown,
  VoiceStartRefused,
  type AgentReply,
  type CallCheck,
  type RealtimeConnection,
  type RealtimeEvent,
  type SendResult,
  type TurnState,
  type VoiceConversation,
  type VoiceDecisionsSession,
  type VoiceGateway,
} from "./ports"
import type { CallAct, CallActAnswer } from "../../workspace/model/decisions-call"
import {
  CALL_LEASE_RENEW_MS,
  HEARING_CHECK_MS,
  hearingHint,
  RESUMED,
  TRANSCRIPT_WAIT_MS,
  VoiceController,
} from "./voice-controller"

const grant: VoiceCall = {
  transport: "scripted",
  callUrl: "ws://127.0.0.1:1/realtime",
  clientSecret: "ek_1",
  expiresAtMs: 60_000,
  model: "gpt-realtime",
}

class FakeConnection implements RealtimeConnection {
  readonly sent: RealtimeEvent[] = []
  closed = false
  microphone: boolean | null = null
  speaker: boolean | null = null
  private listener: (event: RealtimeEvent) => void = () => {}
  private closedListener: () => void = () => {}
  send(event: RealtimeEvent) {
    this.sent.push(event)
  }
  onEvent(listener: (event: RealtimeEvent) => void) {
    this.listener = listener
  }
  onClosed(listener: () => void) {
    this.closedListener = listener
  }
  levels() {
    return { input: 0.5, output: 0.25 }
  }
  setMicrophone(on: boolean) {
    this.microphone = on
  }
  setSpeaker(on: boolean) {
    this.speaker = on
  }
  found: CallCheck = {
    answered: true,
    microphoneLive: true,
    audioSent: true,
    microphoneSound: true,
  }
  checks = 0
  check() {
    this.checks++
    return Promise.resolve(this.found)
  }
  close() {
    this.closed = true
  }
  /** The provider sends `event`. */
  emit(event: RealtimeEvent) {
    this.listener(event)
  }
  drop() {
    this.closedListener()
  }
  /** What the window told the voice as context. */
  told(): string[] {
    return this.sent.flatMap((event) => {
      const item = event.item as
        { type?: string; content?: { text: string }[] } | undefined
      return event.type === "conversation.item.create" && item?.type === "message"
        ? [item.content![0].text]
        : []
    })
  }
  outputs(): string[] {
    return this.sent.flatMap((event) => {
      const item = event.item as { type?: string; output?: string } | undefined
      return item?.type === "function_call_output" ? [item.output!] : []
    })
  }
  responses(): number {
    return this.sent.filter((event) => event.type === "response.create").length
  }
}

class FakeConversation implements VoiceConversation {
  readonly sent: string[] = []
  /** The turn each message sent started, in order. */
  readonly turnsSent: string[] = []
  readonly ends = new Map<string, AgentReply>()
  sendAnswer: SendResult = "sent"
  stopAnswer = true
  stops = 0
  turns = "Person: hi\nAgent: hello"
  listeners = new Set<() => void>()
  async send(text: string) {
    this.sent.push(text)
    const turn = `turn-${this.sent.length}`
    this.turnsSent.push(turn)
    return { result: this.sendAnswer, turn }
  }
  async stop() {
    this.stops++
    return this.stopAnswer
  }
  recentTurns() {
    return this.turns
  }
  /** Turns the conversation no longer shows. */
  readonly gone = new Set<string>()
  turnState(turn: string): TurnState {
    const reply = this.ends.get(turn)
    if (this.gone.has(turn)) return { kind: "absent" }
    return reply ? { kind: "ended", reply } : { kind: "open" }
  }
  onChange(listener: () => void) {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }
  /** `turns` (every one sent and not ended, by default) end, saying `reply`. */
  end(reply: AgentReply, turns: readonly string[] = this.turnsSent) {
    for (const turn of turns) if (!this.ends.has(turn)) this.ends.set(turn, reply)
    this.changed()
  }
  changed() {
    for (const listener of this.listeners) listener()
  }
}

function manualTimers() {
  const pending = new Map<number, { run: () => void; at: number }>()
  let next = 0
  let now = 0
  return {
    timers: {
      setTimeout: (run: () => void, ms: number) => {
        pending.set(++next, { run, at: now + ms })
        return next
      },
      clearTimeout: (handle: unknown) => void pending.delete(handle as number),
    },
    fire() {
      for (const [handle, { run }] of [...pending]) {
        pending.delete(handle)
        run()
      }
    },
    async advance(ms: number) {
      const until = now + ms
      for (;;) {
        const due = [...pending]
          .filter(([, timer]) => timer.at <= until)
          .sort(([, a], [, b]) => a.at - b.at)[0]
        if (!due) break
        now = due[1].at
        pending.delete(due[0])
        due[1].run()
        await settle()
      }
      now = until
    },
    pending,
  }
}

function setup(
  options: {
    start?: () => Promise<VoiceCall>
    startDecisions?: () => Promise<VoiceCall>
    connect?: (call: VoiceCall, signal: AbortSignal) => Promise<RealtimeConnection>
    read?: VoiceGateway["read"]
    renewCall?: VoiceGateway["renewCall"]
    endCall?: VoiceGateway["endCall"]
  } = {},
) {
  const connection = new FakeConnection()
  const conversation = new FakeConversation()
  const clock = manualTimers()
  const startCall = vi.fn(options.start ?? (async () => grant))
  const startDecisionsCall = vi.fn(
    options.startDecisions ?? options.start ?? (async () => decisionGrant),
  )
  const read = vi.fn(options.read ?? (async () => ({ kind: "read" as const, text: "" })))
  const renewCall = vi.fn(options.renewCall ?? (async () => 60_000))
  const endCall = vi.fn(options.endCall ?? (async () => {}))
  const connect = vi.fn(
    options.connect ?? (async (_call: VoiceCall, _signal: AbortSignal) => connection),
  )
  const controller = new VoiceController({
    gateway: { startCall, startDecisionsCall, read, renewCall, endCall },
    transports: { webrtc: { connect }, scripted: { connect } },
    conversations: () => conversation,
    timers: clock.timers,
  })
  return {
    controller,
    connection,
    conversation,
    clock,
    startCall,
    startDecisionsCall,
    connect,
    read,
    renewCall,
    endCall,
  }
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0))

/** The person says `transcript` as item `id`, and the voice decides to send it. */
function says(connection: FakeConnection, id: string, transcript: string) {
  connection.emit({ type: "input_audio_buffer.committed", item_id: id })
  connection.emit({
    type: "conversation.item.input_audio_transcription.completed",
    item_id: id,
    transcript,
  })
}

/** The voice's response completes, having called tool `name`. */
function calls(
  connection: FakeConnection,
  name: string,
  callId: string,
  status = "completed",
  given?: Record<string, unknown>,
) {
  connection.emit({
    type: "response.done",
    response: {
      status,
      output: [
        {
          type: "function_call",
          name,
          call_id: callId,
          ...(given ? { arguments: JSON.stringify(given) } : {}),
        },
      ],
    },
  })
}

const ASK_ID = "a".repeat(32)

class FakeDecisionsSession implements VoiceDecisionsSession {
  readonly acts: CallAct[] = []
  answer: (act: CallAct) => CallActAnswer = (act) => {
    switch (act.kind) {
      case "open":
        return "opened"
      case "fill":
      case "fill-own":
      case "rethink":
        return "filled"
      case "send":
        return "held"
      case "undo":
        return "undone"
      case "later":
        return "moved"
    }
  }
  act(act: CallAct): CallActAnswer {
    this.acts.push(act)
    return this.answer(act)
  }
}

const decisionGrant: VoiceCall = {
  ...grant,
  grantId: "11111111-1111-4111-8111-111111111111",
  leaseExpiresAtMs: 60_000,
}

/** The voice sends what it heard, and the agent starts on it. */
async function sends(connection: FakeConnection, text: string) {
  says(connection, `heard-${text}`, text)
  calls(connection, "send_to_agent", `call-${text}`)
  await settle()
  connection.emit({ type: "response.done", response: { status: "completed" } })
}

describe("VoiceController", () => {
  it("V1, V4: starts a call for the conversation and gives the voice its context", async () => {
    const { controller, connection, startCall } = setup()
    await controller.start("s-1")
    expect(startCall).toHaveBeenCalledWith("s-1")
    expect(controller.snapshot()).toMatchObject({ phase: "listening", sessionId: "s-1" })
    expect(connection.told()).toEqual(["Chat so far:\nPerson: hi\nAgent: hello"])
    expect(connection.microphone).toBe(true)
    expect(controller.levels()).toEqual({ input: 0.5, output: 0.25 })
  })

  it("V2: a refused start says why and leaves nothing to end", async () => {
    const { controller, connect } = setup({
      start: async () => {
        throw new VoiceStartRefused("Voice calls need an OpenAI API key.", "key")
      },
    })
    await controller.start("s-1")
    expect(controller.snapshot()).toMatchObject({
      phase: "failed",
      notice: "Voice calls need an OpenAI API key.",
      // The notice offers to add the key in place.
      fix: "key",
    })
    expect(connect).not.toHaveBeenCalled()
    controller.dismiss()
    expect(controller.snapshot().phase).toBe("idle")
  })

  it("V3: a transport that cannot open says why", async () => {
    const { controller } = setup({
      connect: async () => {
        throw new TransportRefused("Nessa can’t use the microphone.")
      },
    })
    await controller.start("s-1")
    expect(controller.snapshot()).toMatchObject({
      phase: "failed",
      notice: "Nessa can’t use the microphone.",
    })
  })

  it("V5: ended while connecting, a late connection is closed", async () => {
    let open!: (connection: RealtimeConnection) => void
    const late = new FakeConnection()
    const { controller } = setup({
      connect: () => new Promise((resolve) => (open = resolve)),
    })
    const starting = controller.start("s-1")
    await settle()
    controller.end()
    open(late)
    await starting
    expect(late.closed).toBe(true)
    expect(controller.snapshot().phase).toBe("idle")
  })

  it("V6, V7, V8: live words show, then the tidied transcript is sent as the person's message", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.speech_started" })
    connection.emit({
      type: "conversation.item.input_audio_transcription.delta",
      item_id: "i1",
      delta: "um check",
    })
    expect(controller.snapshot().hearing).toBe("um check")
    says(connection, "i1", "um, check the the tests")
    expect(controller.snapshot().hearing).toBe("")
    calls(connection, "send_to_agent", "c1")
    await settle()
    expect(conversation.sent).toEqual(["Check the tests"])
    expect(connection.outputs()).toEqual(["sent"])
    expect(controller.snapshot().phase).toBe("speaking")
    connection.emit({ type: "response.done" })
    expect(controller.snapshot().phase).toBe("working")
  })

  it("V8: everything said since the last send goes as one message, and nothing twice", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    says(connection, "i1", "Open the settings.")
    says(connection, "i2", "And the voice row.")
    calls(connection, "send_to_agent", "c1")
    await settle()
    calls(connection, "send_to_agent", "c2")
    await settle()
    await settle()
    expect(conversation.sent).toEqual(["Open the settings. And the voice row."])
    expect(connection.outputs()).toEqual(["sent", "nothing_heard"])
  })

  it("V9: waits for a transcript the send covers, then sends", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.committed", item_id: "i1" })
    calls(connection, "send_to_agent", "c1")
    await settle()
    expect(conversation.sent).toEqual([])
    connection.emit({
      type: "conversation.item.input_audio_transcription.completed",
      item_id: "i1",
      transcript: "run the build",
    })
    await settle()
    expect(conversation.sent).toEqual(["Run the build"])
  })

  it("V8: a later request never reaches the agent ahead of one waiting for its words", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.committed", item_id: "i1" })
    calls(connection, "send_to_agent", "c1")
    await settle()
    says(connection, "i2", "then deploy it")
    calls(connection, "send_to_agent", "c2")
    await settle()
    expect(conversation.sent).toEqual([])
    connection.emit({
      type: "conversation.item.input_audio_transcription.completed",
      item_id: "i1",
      transcript: "first run the tests",
    })
    await settle()
    await settle()
    expect(conversation.sent).toEqual(["First run the tests", "Then deploy it"])
  })

  it("V9: a transcript that never comes is waited for only so long", async () => {
    const { controller, connection, conversation, clock } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.committed", item_id: "i1" })
    calls(connection, "send_to_agent", "c1")
    await settle()
    // The transcript wait, and the call's hearing check (V18).
    expect(clock.pending.size).toBe(2)
    expect(TRANSCRIPT_WAIT_MS).toBe(5_000)
    clock.fire()
    await settle()
    expect(conversation.sent).toEqual([])
    expect(connection.outputs()).toEqual(["nothing_heard"])
  })

  it("V10: a refused send is answered as not sent", async () => {
    const { controller, connection, conversation } = setup()
    conversation.sendAnswer = "not_sent"
    await controller.start("s-1")
    says(connection, "i1", "deploy it")
    calls(connection, "send_to_agent", "c1")
    await settle()
    expect(connection.outputs()).toEqual(["not_sent"])
    connection.emit({ type: "response.done" })
    expect(controller.snapshot().phase).toBe("listening")
  })

  it("V11, V14: the agent's reply is handed to the voice once the response speaking is done", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    await sends(connection, "run the tests")
    connection.emit({ type: "response.created" })
    conversation.end({ text: "All 12 tests pass.", ended: "finished" })
    expect(connection.told().at(-1)).toBe("Agent reply:\nAll 12 tests pass.")
    expect(connection.responses()).toBe(1)
    connection.emit({ type: "response.done" })
    expect(connection.responses()).toBe(2)
    expect(controller.snapshot().phase).toBe("speaking")
  })

  it("V11: a stopped or failed turn is said as such", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    await sends(connection, "one")
    conversation.end({ text: "", ended: "stopped" })
    connection.emit({ type: "response.done", response: { status: "completed" } })
    await sends(connection, "two")
    conversation.end({ text: "partial", ended: "failed" })
    expect(connection.told().slice(-2)).toEqual([
      "Agent reply: the agent's turn was stopped.",
      "Agent reply: the agent's turn failed.\npartial",
    ])
  })

  it("V13: stop_agent stops the turn as the Stop button does", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    calls(connection, "stop_agent", "c1")
    await settle()
    conversation.stopAnswer = false
    calls(connection, "stop_agent", "c2")
    await settle()
    calls(connection, "rm_rf", "c3")
    await settle()
    expect(conversation.stops).toBe(2)
    expect(connection.outputs()).toEqual(["stopped", "nothing_running", "unknown_tool"])
  })

  it("V15: muting the microphone clears what was half heard", async () => {
    const { controller, connection } = setup()
    await controller.start("s-1")
    controller.setMicrophone(false)
    controller.setSpeaker(false)
    expect(connection.microphone).toBe(false)
    expect(connection.speaker).toBe(false)
    expect(connection.sent.at(-1)).toEqual({ type: "input_audio_buffer.clear" })
    expect(controller.snapshot()).toMatchObject({ microphoneOn: false, speakerOn: false })
  })

  it("V16: ending closes the call and stops listening to the conversation", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    controller.end()
    expect(connection.closed).toBe(true)
    expect(conversation.listeners.size).toBe(0)
    expect(controller.snapshot().phase).toBe("idle")
  })

  it("V16: one call per window: starting another ends the first", async () => {
    const { controller, connection } = setup()
    await controller.start("s-1")
    await controller.start("s-2")
    expect(connection.closed).toBe(true)
    expect(controller.snapshot().sessionId).toBe("s-2")
  })

  it("V17: a call that drops says so", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.drop()
    expect(controller.snapshot()).toMatchObject({
      phase: "dropped",
      notice: "The call dropped.",
    })
    expect(conversation.listeners.size).toBe(0)
  })

  it("an end while a send waits sends nothing", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.committed", item_id: "i1" })
    calls(connection, "send_to_agent", "c1")
    await settle()
    controller.end()
    await settle()
    expect(conversation.sent).toEqual([])
  })

  it("V11: a turn the voice did not send is not read out", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    conversation.end({ text: "Typed in the composer.", ended: "finished" })
    expect(connection.told().some((text) => text.startsWith("Agent reply:"))).toBe(false)
    expect(controller.snapshot().phase).toBe("listening")
  })

  it("V12: what every turn the voice sent said is handed over once all have ended", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    await sends(connection, "first")
    await sends(connection, "second")
    expect(controller.snapshot().phase).toBe("working")
    conversation.end({ text: "One.", ended: "finished" }, ["turn-1"])
    expect(controller.snapshot().phase).toBe("working")
    expect(connection.told().some((text) => text.startsWith("Agent reply:"))).toBe(false)
    conversation.end({ text: "Two.", ended: "stopped" }, ["turn-2"])
    expect(connection.told().at(-1)).toBe(
      "Agent reply: the agent's turn was stopped.\nOne.\n\nTwo.",
    )
    connection.emit({ type: "response.done", response: { status: "completed" } })
    expect(controller.snapshot().phase).toBe("listening")
    // Handed over once: a later change tells the voice nothing more.
    const told = connection.told().length
    conversation.changed()
    expect(connection.told()).toHaveLength(told)
  })

  it("an end seen once is kept, and a turn shown then gone has ended", async () => {
    const { connection, conversation, controller } = setup()
    await controller.start("s-1")
    await sends(connection, "first")
    await sends(connection, "second")
    await sends(connection, "third")
    conversation.end({ text: "One.", ended: "finished" }, ["turn-1"])
    // The view moves on: the first turn's end and the second turn leave it.
    conversation.gone.add("turn-1")
    conversation.gone.add("turn-2")
    conversation.changed()
    expect(controller.snapshot().phase).toBe("working")
    conversation.end({ text: "Three.", ended: "finished" }, ["turn-3"])
    expect(connection.told().at(-1)).toBe("Agent reply:\nOne.\n\nThree.")
  })

  it("a turn already ended when its send is answered is handed over at once", async () => {
    const { controller, connection, conversation } = setup()
    conversation.ends.set("turn-1", { text: "Quick.", ended: "finished" })
    await controller.start("s-1")
    await sends(connection, "fast")
    expect(connection.told().at(-1)).toBe("Agent reply:\nQuick.")
  })

  it("an unanswered send is said as unknown and not waited on", async () => {
    const { controller, connection, conversation } = setup()
    conversation.sendAnswer = "unknown"
    await controller.start("s-1")
    says(connection, "i1", "deploy it")
    calls(connection, "send_to_agent", "c1")
    await settle()
    expect(connection.outputs()).toEqual(["unknown"])
    connection.emit({ type: "response.done", response: { status: "completed" } })
    expect(controller.snapshot().phase).toBe("listening")
  })

  it("a turn that ends before its send is answered still ends the work", async () => {
    const { controller, connection, conversation } = setup()
    let answer!: (sent: SendResult) => void
    conversation.send = async (text: string) => {
      conversation.sent.push(text)
      conversation.turnsSent.push("turn-1")
      return {
        result: await new Promise<SendResult>((resolve) => (answer = resolve)),
        turn: "turn-1",
      }
    }
    await controller.start("s-1")
    says(connection, "i1", "quick one")
    calls(connection, "send_to_agent", "c1")
    await settle()
    conversation.end({ text: "Done.", ended: "finished" })
    answer("sent")
    await settle()
    // The reply's response, then the one answering the tool.
    connection.emit({ type: "response.done", response: { status: "completed" } })
    connection.emit({ type: "response.done", response: { status: "completed" } })
    expect(controller.snapshot().phase).toBe("listening")
  })

  it("V12: a send queued behind an unanswered one holds back the first turn's reply", async () => {
    const { controller, connection, conversation } = setup()
    const answers: ((sent: SendResult) => void)[] = []
    conversation.send = async (text: string) => {
      conversation.sent.push(text)
      const turn = `turn-${conversation.sent.length}`
      conversation.turnsSent.push(turn)
      return {
        result: await new Promise<SendResult>((resolve) => answers.push(resolve)),
        turn,
      }
    }
    await controller.start("s-1")
    says(connection, "i1", "first")
    calls(connection, "send_to_agent", "c1")
    await settle()
    says(connection, "i2", "second")
    calls(connection, "send_to_agent", "c2")
    await settle()
    // The first turn ends before its send is answered; the second waits.
    conversation.end({ text: "One.", ended: "finished" }, ["turn-1"])
    answers[0]?.("sent")
    await settle()
    expect(connection.told().some((text) => text.startsWith("Agent reply:"))).toBe(false)
    expect(conversation.sent).toEqual(["First", "Second"])
    answers[1]?.("sent")
    await settle()
    conversation.end({ text: "Two.", ended: "finished" }, ["turn-2"])
    expect(connection.told().filter((text) => text.startsWith("Agent reply:"))).toEqual([
      "Agent reply:\nOne.\n\nTwo.",
    ])
  })

  it("V13: a stop withdraws a send still queued and lands after the one on its way", async () => {
    const { controller, connection, conversation } = setup()
    const order: string[] = []
    const answers: ((sent: SendResult) => void)[] = []
    conversation.send = async (text: string) => {
      order.push(`send:${text}`)
      conversation.sent.push(text)
      const turn = `turn-${conversation.sent.length}`
      conversation.turnsSent.push(turn)
      return {
        result: await new Promise<SendResult>((resolve) => answers.push(resolve)),
        turn,
      }
    }
    conversation.stop = async () => {
      order.push("stop")
      return true
    }
    await controller.start("s-1")
    says(connection, "i1", "first")
    calls(connection, "send_to_agent", "c1")
    await settle()
    says(connection, "i2", "second")
    calls(connection, "send_to_agent", "c2")
    await settle()
    calls(connection, "stop_agent", "c3")
    await settle()
    expect(order).toEqual(["send:First"])
    answers[0]?.("sent")
    await settle()
    await settle()
    expect(order).toEqual(["send:First", "stop"])
    expect(connection.outputs()).toContain("not_sent")
    expect(connection.outputs()).toContain("stopped")
  })

  it("a tool asked for by a response the person talked over is not called", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    calls(connection, "stop_agent", "c1", "cancelled")
    await settle()
    expect(conversation.stops).toBe(0)
    expect(connection.outputs()).toEqual([])
  })

  it("V14: a response the provider refused frees the voice to speak", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    await sends(connection, "go")
    // The reply asks for a response; the provider refuses it.
    conversation.end({ text: "Done.", ended: "finished" })
    expect(controller.snapshot().phase).toBe("speaking")
    // Another request's refusal changes nothing.
    connection.emit({ type: "error", error: { message: "bad item", event_id: "other" } })
    expect(controller.snapshot().phase).toBe("speaking")
    const asked = connection.sent
      .filter((event) => event.type === "response.create")
      .at(-1)
    connection.emit({
      type: "error",
      error: { message: "rate limited", event_id: asked?.event_id },
    })
    expect(controller.snapshot().phase).toBe("listening")
    await sends(connection, "again")
    expect(connection.responses()).toBe(3)
  })

  it("V9: a transcript that failed is nothing heard, at once", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.committed", item_id: "i1" })
    calls(connection, "send_to_agent", "c1")
    await settle()
    connection.emit({
      type: "conversation.item.input_audio_transcription.failed",
      item_id: "i1",
    })
    await settle()
    await settle()
    expect(conversation.sent).toEqual([])
    expect(connection.outputs()).toEqual(["nothing_heard"])
  })

  it("V16: a call outlives the panes that show its conversation, and says whether one does", async () => {
    const { controller, connection } = setup()
    const first = controller.show("s-1")
    const second = controller.show("s-1")
    await controller.start("s-1")
    expect(controller.chatShown()).toBe(true)
    let told = 0
    controller.subscribe(() => told++)
    first()
    first()
    await settle()
    expect(controller.chatShown()).toBe(true)
    expect(told).toBe(0)
    second()
    await settle()
    expect(connection.closed).toBe(false)
    expect(controller.snapshot().phase).toBe("listening")
    expect(controller.chatShown()).toBe(false)
    expect(told).toBe(1)
    // Shown again, and another conversation's panes say nothing of this call.
    const other = controller.show("s-2")
    const again = controller.show("s-1")
    await settle()
    expect(controller.chatShown()).toBe(true)
    expect(told).toBe(2)
    other()
    await settle()
    expect(told).toBe(2)
    again()
  })

  it("V16: a conversation moved from one pane to another is never told as off screen", async () => {
    const { controller } = setup()
    const first = controller.show("s-1")
    await controller.start("s-1")
    let told = 0
    controller.subscribe(() => told++)
    first()
    // Asked between the two, the answer is still the settled one.
    expect(controller.chatShown()).toBe(true)
    controller.show("s-1")
    await settle()
    expect(told).toBe(0)
    expect(controller.chatShown()).toBe(true)
  })

  it("V5: ending while connecting aborts the connect", async () => {
    let signal!: AbortSignal
    const { controller } = setup({
      connect: (_call, given) => {
        signal = given
        return new Promise(() => {})
      },
    })
    void controller.start("s-1")
    await settle()
    expect(signal.aborted).toBe(false)
    controller.end()
    expect(signal.aborted).toBe(true)
  })

  it("V14: a response refused because the voice is already answering is asked again after", async () => {
    const { controller, connection, conversation } = setup()
    await controller.start("s-1")
    await sends(connection, "go")
    conversation.end({ text: "Done.", ended: "finished" })
    const asked = connection.sent
      .filter((event) => event.type === "response.create")
      .at(-1)
    // The provider answers the person by itself first, then refuses ours.
    connection.emit({ type: "response.created" })
    connection.emit({
      type: "error",
      error: {
        code: "conversation_already_has_active_response",
        event_id: asked?.event_id,
      },
    })
    const before = connection.responses()
    connection.emit({ type: "response.done", response: { status: "completed" } })
    expect(connection.responses()).toBe(before + 1)
    expect(controller.snapshot().phase).toBe("speaking")
  })

  it("V18: a call that hears nothing looks at its own audio and says what it found", async () => {
    const { controller, connection, clock } = setup()
    vi.spyOn(console, "warn").mockImplementation(() => {})
    await controller.start("s-1")
    expect(HEARING_CHECK_MS).toBe(12_000)
    connection.found = {
      answered: true,
      microphoneLive: true,
      audioSent: true,
      microphoneSound: false,
    }
    clock.fire()
    await settle()
    expect(connection.checks).toBe(1)
    expect(controller.snapshot().hint).toBe(
      "No sound is coming from the microphone. Check the input in System Settings › Sound.",
    )
    connection.emit({ type: "input_audio_buffer.speech_started" })
    expect(controller.snapshot().hint).toBeNull()
    vi.restoreAllMocks()
  })

  it("V18: a call that has heard the person does not look", async () => {
    const { controller, connection, clock } = setup()
    await controller.start("s-1")
    connection.emit({ type: "input_audio_buffer.speech_started" })
    clock.fire()
    await settle()
    expect(connection.checks).toBe(0)
    expect(controller.snapshot().hint).toBeNull()
  })

  it("V18: the far end is blamed first, then the sending, then the microphone", () => {
    const quiet = {
      answered: false,
      microphoneLive: true,
      audioSent: false,
      microphoneSound: false,
    }
    expect(hearingHint(quiet)).toMatch(/^OpenAI isn’t answering/)
    expect(hearingHint({ ...quiet, answered: true })).toMatch(
      /^Your voice isn’t being sent/,
    )
    // A microphone the system took away is said before what it leaves unsent.
    expect(hearingHint({ ...quiet, answered: true, microphoneLive: false })).toMatch(
      /^The system stopped giving Nessa the microphone/,
    )
    expect(hearingHint({ ...quiet, answered: true, audioSent: true })).toMatch(
      /^No sound is coming from the microphone/,
    )
    expect(
      hearingHint({
        answered: true,
        microphoneLive: null,
        audioSent: true,
        microphoneSound: null,
      }),
    ).toBeNull()
  })

  it("V18: a check that runs into a mute is dropped, and the unmute checks again", async () => {
    const { controller, connection, clock } = setup()
    vi.spyOn(console, "warn").mockImplementation(() => {})
    await controller.start("s-1")
    connection.found = {
      answered: true,
      microphoneLive: true,
      audioSent: true,
      microphoneSound: false,
    }
    let answer: (found: CallCheck) => void = () => {}
    connection.check = () => {
      connection.checks++
      return new Promise((resolve) => (answer = resolve))
    }
    clock.fire()
    controller.setMicrophone(false)
    answer(connection.found)
    await settle()
    expect(controller.snapshot().hint).toBeNull()
    // Muted, nothing is waiting to check; the unmute schedules a check.
    expect(clock.pending.size).toBe(0)
    controller.setMicrophone(true)
    expect(clock.pending.size).toBe(1)
    connection.check = () => {
      connection.checks++
      return Promise.resolve(connection.found)
    }
    clock.fire()
    await settle()
    expect(connection.checks).toBe(2)
    expect(controller.snapshot().hint).toMatch(/^No sound is coming/)
    controller.setMicrophone(false)
    controller.setMicrophone(true)
    expect(controller.snapshot().hint).toBeNull()
    vi.restoreAllMocks()
  })

  it("V18: an ended call's check is cleared and never shown", async () => {
    const { controller, connection, clock } = setup()
    await controller.start("s-1")
    controller.end()
    expect(clock.pending.size).toBe(0)
    expect(connection.checks).toBe(0)
  })

  it("V18: a check across a mute and unmute is dropped as stale", async () => {
    const { controller, connection, clock } = setup()
    await controller.start("s-1")
    let answer: (found: CallCheck) => void = () => {}
    connection.check = () => {
      connection.checks++
      return new Promise((resolve) => (answer = resolve))
    }
    clock.fire()
    controller.setMicrophone(false)
    controller.setMicrophone(true)
    // What it found was measured partly muted.
    answer({
      answered: true,
      microphoneLive: true,
      audioSent: true,
      microphoneSound: false,
    })
    await settle()
    expect(controller.snapshot().hint).toBeNull()
  })

  it("V18: a sending check that could not be read is no fault", () => {
    expect(
      hearingHint({
        answered: true,
        microphoneLive: null,
        audioSent: null,
        microphoneSound: null,
      }),
    ).toBeNull()
  })
  describe("pause and resume", () => {
    /** A setup whose every connect opens a new connection, kept in order. */
    function reconnecting() {
      const opened: FakeConnection[] = []
      const made = setup({
        connect: async () => {
          const next = new FakeConnection()
          opened.push(next)
          return next
        },
      })
      return { ...made, opened }
    }

    it("V19: pausing hangs up with the provider, keeps the call, and lets go of nothing else", async () => {
      const { controller, opened, startCall, clock } = reconnecting()
      await controller.start("s-1")
      const first = opened[0]
      controller.pause()
      expect(first.closed).toBe(true)
      expect(controller.snapshot()).toMatchObject({ phase: "paused", sessionId: "s-1" })
      expect(controller.levels()).toEqual({ input: 0, output: 0 })
      // No hearing check runs against a call that is not there.
      clock.fire()
      await settle()
      expect(first.checks).toBe(0)
      // The old connection's late events change nothing.
      first.emit({ type: "input_audio_buffer.speech_started" })
      first.emit({ type: "response.created" })
      expect(controller.snapshot().phase).toBe("paused")
      // Pausing twice is pausing once.
      controller.pause()
      expect(startCall).toHaveBeenCalledTimes(1)
    })

    it("V20: resuming opens a new connection, handed the chat and what was said before", async () => {
      const { controller, opened, startCall } = reconnecting()
      await controller.start("s-1")
      const first = opened[0]
      says(first, "i1", "Look at the failing build.")
      first.emit({ type: "response.created" })
      first.emit({ type: "response.output_audio_transcript.delta", delta: "Sure, " })
      first.emit({ type: "response.output_audio_transcript.delta", delta: "sending it." })
      first.emit({ type: "response.done", response: { status: "completed" } })
      const said = [
        { who: "person", text: "Look at the failing build." },
        { who: "voice", text: "Sure, sending it." },
      ]
      expect(controller.snapshot().transcript).toEqual(said)
      controller.pause()
      // What was said stays on screen through the pause and the resume.
      expect(controller.snapshot().transcript).toEqual(said)
      await controller.resume()
      expect(controller.snapshot().transcript).toEqual(said)
      expect(startCall).toHaveBeenCalledTimes(2)
      expect(startCall).toHaveBeenLastCalledWith("s-1")
      const second = opened[1]
      expect(second.closed).toBe(false)
      expect(controller.snapshot()).toMatchObject({
        phase: "listening",
        sessionId: "s-1",
      })
      expect(second.told()).toEqual([
        "Chat so far:\nPerson: hi\nAgent: hello",
        `${RESUMED}\nPerson: Look at the failing build.\nVoice: Sure, sending it.`,
      ])
      // The new connection is the call's: what it hears counts.
      second.emit({ type: "input_audio_buffer.speech_started" })
      second.emit({ type: "response.created" })
      expect(controller.snapshot().phase).toBe("speaking")
    })

    it("a new call starts with nothing said, and an ended one takes its lines with it", async () => {
      const { controller, opened } = reconnecting()
      await controller.start("s-1")
      says(opened[0], "i1", "Look at the failing build.")
      expect(controller.snapshot().transcript).toHaveLength(1)
      controller.end()
      expect(controller.snapshot().transcript).toEqual([])
      await controller.start("s-1")
      expect(controller.snapshot().transcript).toEqual([])
    })

    it("V21: a reply that ends while paused is kept and handed over on resume", async () => {
      const { controller, opened, conversation } = reconnecting()
      await controller.start("s-1")
      await sends(opened[0], "Run the tests")
      expect(controller.snapshot().phase).toBe("working")
      controller.pause()
      conversation.end({ text: "All green.", ended: "finished" })
      expect(controller.snapshot().phase).toBe("paused")
      await controller.resume()
      const second = opened[1]
      expect(second.told().at(-1)).toBe("Agent reply:\nAll green.")
      expect(second.responses()).toBe(1)
    })

    it("V21: a send under way when the call pauses still reaches the agent", async () => {
      const { controller, opened, conversation } = reconnecting()
      await controller.start("s-1")
      says(opened[0], "i1", "Fix the lint.")
      calls(opened[0], "send_to_agent", "c1")
      controller.pause()
      await settle()
      expect(conversation.sent).toEqual(["Fix the lint."])
      expect(controller.snapshot().phase).toBe("paused")
      // Nothing is asked of a connection that is gone.
      expect(opened[0].responses()).toBe(0)
    })

    it("V21: a reply that ends while a resume still connects is handed over once it opens", async () => {
      const opened: FakeConnection[] = []
      let open: ((connection: FakeConnection) => void) | null = null
      const { controller, conversation } = setup({
        connect: () =>
          new Promise((resolve) => {
            const next = new FakeConnection()
            opened.push(next)
            if (opened.length === 1) resolve(next)
            else open = () => resolve(next)
          }),
      })
      await controller.start("s-1")
      await sends(opened[0], "Run the tests")
      controller.pause()
      const resuming = controller.resume()
      await settle()
      expect(controller.snapshot().phase).toBe("connecting")
      conversation.end({ text: "All green.", ended: "finished" })
      open!(opened[1])
      await resuming
      expect(opened[1].told().at(-1)).toBe("Agent reply:\nAll green.")
    })

    it("V21: a turn seen open while paused, then gone from the window, has ended", async () => {
      const { controller, opened, conversation } = reconnecting()
      await controller.start("s-1")
      says(opened[0], "i1", "Run the tests.")
      calls(opened[0], "send_to_agent", "c1")
      // Paused before the send is answered: the turn starts while paused.
      controller.pause()
      await settle()
      expect(conversation.sent).toEqual(["Run the tests."])
      // Seen open while paused, then it leaves the window.
      conversation.changed()
      conversation.gone.add("turn-1")
      conversation.changed()
      await controller.resume()
      expect(opened[1].told().at(-1)).toBe(
        "Agent reply:\n(The agent finished without saying anything.)",
      )
      expect(controller.snapshot().phase).not.toBe("working")
    })

    it("V19: speech not yet written down when the call pauses is nothing heard", async () => {
      const { controller, opened, conversation, clock } = reconnecting()
      await controller.start("s-1")
      // Heard and committed, its transcript still on its way, and sent.
      opened[0].emit({ type: "input_audio_buffer.committed", item_id: "i1" })
      calls(opened[0], "send_to_agent", "c1")
      controller.pause()
      await settle()
      // Not waited out: the send went on at once with nothing to say.
      expect(clock.pending.size).toBe(0)
      expect(conversation.sent).toEqual([])
      // After resume a send does not wait for it either.
      await controller.resume()
      says(opened[1], "i2", "Fix the lint.")
      calls(opened[1], "send_to_agent", "c2")
      await settle()
      expect(conversation.sent).toEqual(["Fix the lint."])
    })

    it("V19: a tool answer from before the pause never reaches the resumed connection", async () => {
      let release!: () => void
      const { controller, opened, conversation } = reconnecting()
      conversation.send = async (text: string) => {
        await new Promise<void>((done) => (release = done))
        conversation.sent.push(text)
        conversation.turnsSent.push("turn-1")
        return { result: "sent" as const, turn: "turn-1" }
      }
      await controller.start("s-1")
      says(opened[0], "i1", "Fix the lint.")
      calls(opened[0], "send_to_agent", "c1")
      await settle()
      controller.pause()
      await controller.resume()
      release()
      await settle()
      expect(conversation.sent).toEqual(["Fix the lint."])
      expect(opened[1].outputs()).toEqual([])
      expect(opened[0].outputs()).toEqual([])
    })

    it("V22: paused while it connects, the late connection is closed and the call stays paused", async () => {
      let open!: (connection: RealtimeConnection) => void
      const late = new FakeConnection()
      const { controller } = setup({
        connect: () => new Promise((resolve) => (open = resolve)),
      })
      const starting = controller.start("s-1")
      await settle()
      controller.pause()
      open(late)
      await starting
      expect(late.closed).toBe(true)
      expect(controller.snapshot().phase).toBe("paused")
    })

    it("V22: a resume that cannot connect fails the call and says so", async () => {
      let refuse = false
      const { controller } = setup({
        start: async () => {
          if (refuse) throw new Error("offline")
          return grant
        },
      })
      await controller.start("s-1")
      controller.pause()
      refuse = true
      await controller.resume()
      expect(controller.snapshot()).toMatchObject({
        phase: "failed",
        notice: "Couldn’t resume the call.",
      })
    })

    it("V22: ending a paused call ends it", async () => {
      const { controller } = reconnecting()
      await controller.start("s-1")
      controller.pause()
      controller.end()
      expect(controller.snapshot().phase).toBe("idle")
      await controller.resume()
      expect(controller.snapshot().phase).toBe("idle")
    })

    it("V22: the microphone switch set while paused is the one the resumed call uses", async () => {
      const { controller, opened } = reconnecting()
      await controller.start("s-1")
      controller.pause()
      controller.setMicrophone(false)
      await controller.resume()
      expect(opened[1].microphone).toBe(false)
      expect(controller.snapshot().microphoneOn).toBe(false)
    })
  })

  describe("decision calls", () => {
    const decisionSetup = (read?: VoiceGateway["read"]) =>
      setup({ startDecisions: async () => decisionGrant, ...(read ? { read } : {}) })

    it("DVOICE-001: starts one Decisions session call without binding a single chat", async () => {
      const { controller, connection, conversation, startDecisionsCall } = decisionSetup()
      const session = new FakeDecisionsSession()
      expect(await controller.startDecisions(session)).toBe("started")
      expect(startDecisionsCall).toHaveBeenCalledOnce()
      expect(controller.snapshot()).toMatchObject({
        phase: "speaking",
        sessionId: null,
        decisionsCall: true,
      })
      expect(connection.sent.some((event) => event.type === "response.create")).toBe(true)
      expect(connection.told()).toEqual([])
      expect(conversation.listeners.size).toBe(0)
    })

    it("DVOICE-001: a Decisions call answered without a grant does not open", async () => {
      const { controller, connect } = setup({ startDecisions: async () => grant })
      expect(await controller.startDecisions(new FakeDecisionsSession())).toBe(
        "unavailable",
      )
      expect(controller.snapshot()).toMatchObject({
        phase: "failed",
        decisionsCall: true,
      })
      expect(connect).not.toHaveBeenCalled()
    })

    it("DVOICE-002: reads require an askId and go through the call's grant", async () => {
      const { controller, connection, read } = decisionSetup(async () => ({
        kind: "read",
        text: "fn handle() {}",
        next: 20_480,
      }))
      await controller.startDecisions(new FakeDecisionsSession())
      calls(connection, "read_file", "call-1", "completed", {
        askId: ASK_ID,
        path: "billing/webhook.rs",
        offset: 4096,
        extra: "dropped",
      })
      expect(controller.snapshot().phase).toBe("working")
      await settle()
      expect(read).toHaveBeenCalledWith(decisionGrant.grantId, ASK_ID, "read_file", {
        path: "billing/webhook.rs",
        offset: 4096,
      })
      expect(connection.outputs()).toEqual([
        "fn handle() {}\n(More follows: read on with offset 20480.)",
      ])
      expect(controller.snapshot().phase).toBe("speaking")
    })

    it("DVOICE-002: a read without askId is refused before calling the gateway", async () => {
      const { controller, connection, read } = decisionSetup()
      await controller.startDecisions(new FakeDecisionsSession())
      calls(connection, "list_files", "call-1", "completed", { path: "" })
      await settle()
      expect(read).not.toHaveBeenCalled()
      expect(connection.outputs()).toEqual(["missing_ask_id"])
    })

    it("DVOICE-003: voice never calls chat tools and requires read-back before decide", async () => {
      const { controller, connection, conversation } = decisionSetup()
      const session = new FakeDecisionsSession()
      await controller.startDecisions(session)
      calls(connection, "send_to_agent", "call-0")
      calls(connection, "pick_choice", "call-1", "completed", {
        askId: ASK_ID,
        choice: 2,
        note: "keep metrics",
      })
      await settle()
      expect(session.acts).toEqual([
        { kind: "fill", askId: ASK_ID, choice: 1, note: "keep metrics" },
      ])
      calls(connection, "decide", "call-2", "completed", { askId: ASK_ID })
      await settle()
      expect(connection.outputs().at(-1)).toBe(
        "Read the choice back to the person before sending.",
      )
      connection.emit({ type: "response.created" })
      connection.emit({
        type: "response.output_audio_transcript.delta",
        delta: "Option B, add a retry queue, with note keep metrics.",
      })
      calls(connection, "decide", "call-3", "completed", { askId: ASK_ID })
      await settle()
      expect(session.acts.at(-1)).toEqual({
        kind: "send",
        askId: ASK_ID,
        grantId: decisionGrant.grantId,
      })
      expect(connection.outputs().at(-1)).toBe(
        "held: sending after 4 seconds unless undone",
      )
      expect(conversation.sent).toEqual([])
    })

    it("DVOICE-003: open_decision, undo, later, rethink, and own words name their ask", async () => {
      const { controller, connection } = decisionSetup()
      const session = new FakeDecisionsSession()
      await controller.startDecisions(session)
      calls(connection, "open_decision", "c1", "completed", { askId: ASK_ID })
      calls(connection, "pick_choice", "c2", "completed", {
        askId: ASK_ID,
        text: " my own words ",
      })
      calls(connection, "rethink", "c3", "completed", {
        askId: ASK_ID,
        reason: "wrong branch",
      })
      calls(connection, "later", "c4", "completed", { askId: ASK_ID })
      calls(connection, "undo", "c5", "completed", { askId: ASK_ID })
      await settle()
      expect(session.acts).toEqual([
        { kind: "open", askId: ASK_ID },
        { kind: "fill-own", askId: ASK_ID, text: "my own words" },
        { kind: "rethink", askId: ASK_ID, reason: "wrong branch" },
        { kind: "later", askId: ASK_ID },
        { kind: "undo", askId: ASK_ID },
      ])
      expect(connection.outputs()).toEqual([
        "opened",
        "filled",
        "filled",
        "moved",
        "undone",
      ])
    })

    it("DVOICE-003: undo after hold ended reports already-sent message", async () => {
      const { controller, connection } = decisionSetup()
      const session = new FakeDecisionsSession()
      session.answer = () => "already-sent"
      await controller.startDecisions(session)
      calls(connection, "undo", "c1", "completed", { askId: ASK_ID })
      await settle()
      expect(connection.outputs()).toEqual([
        "That one was already sent. Want me to send a change?",
      ])
    })

    it("DVOICE-006: renews the lease while open and calls endCall on teardown", async () => {
      const { controller, clock, renewCall, endCall } = decisionSetup()
      await controller.startDecisions(new FakeDecisionsSession())
      expect(CALL_LEASE_RENEW_MS).toBe(10_000)
      await clock.advance(CALL_LEASE_RENEW_MS)
      expect(renewCall).toHaveBeenCalledWith(decisionGrant.grantId)
      controller.end()
      await settle()
      expect(endCall).toHaveBeenCalledWith(decisionGrant.grantId)
    })

    it("DVOICE-006: one failed renewal is asked again and the call goes on", async () => {
      const renew = vi.fn(async () => 60_000).mockRejectedValueOnce(new Error("offline"))
      const { controller, clock, renewCall, endCall } = setup({
        startDecisions: async () => decisionGrant,
        renewCall: renew,
      })
      await controller.startDecisions(new FakeDecisionsSession())
      await clock.advance(CALL_LEASE_RENEW_MS)
      expect(renewCall).toHaveBeenCalledTimes(1)
      expect(controller.snapshot().phase).toBe("speaking")
      await clock.advance(2_000)
      expect(renewCall).toHaveBeenCalledTimes(2)
      await clock.advance(25_000)
      expect(controller.snapshot().phase).toBe("speaking")
      expect(endCall).not.toHaveBeenCalled()
    })

    it("DVOICE-006: the call ends once no renewal has succeeded for a whole lease", async () => {
      const renewals = [
        async () => Promise.reject(new Error("offline")),
        () => new Promise<number>(() => {}),
      ]
      for (const renew of renewals) {
        const { controller, clock } = setup({
          startDecisions: async () => decisionGrant,
          renewCall: renew,
        })
        await controller.startDecisions(new FakeDecisionsSession())
        await clock.advance(29_000)
        expect(controller.snapshot().phase).toBe("speaking")
        await clock.advance(1_000)
        expect(controller.snapshot()).toMatchObject({
          phase: "dropped",
          notice: "The call timed out.",
        })
        expect(clock.pending.size).toBe(0)
      }
    })

    it("DVOICE-006: a call the gateway no longer knows ends at once", async () => {
      const { controller, clock, renewCall } = setup({
        startDecisions: async () => decisionGrant,
        renewCall: async () => Promise.reject(new VoiceCallUnknown()),
      })
      await controller.startDecisions(new FakeDecisionsSession())
      await clock.advance(CALL_LEASE_RENEW_MS)
      expect(controller.snapshot()).toMatchObject({
        phase: "dropped",
        notice: "The call timed out.",
      })
      await clock.advance(60_000)
      expect(renewCall).toHaveBeenCalledTimes(1)
    })

    it("DVOICE-004: captures transcript lines and forwards tellDecisions notices", async () => {
      const { controller, connection } = decisionSetup()
      await controller.startDecisions(new FakeDecisionsSession())
      says(connection, "u1", "Pick option B")
      connection.emit({ type: "response.created" })
      connection.emit({
        type: "response.output_audio_transcript.delta",
        delta: "Option B, keeping the queue.",
      })
      connection.emit({ type: "response.done", response: { status: "completed" } })
      controller.tellDecisions("Now showing: Webhook retries")
      expect(controller.snapshot().transcript).toEqual([
        { who: "person", text: "Pick option B" },
        { who: "voice", text: "Option B, keeping the queue." },
      ])
      expect(connection.told()).toEqual(["Now showing: Webhook retries"])
    })

    it("DVOICE-003: cancelled response does not satisfy read-back before decide", async () => {
      const { controller, connection } = decisionSetup()
      const session = new FakeDecisionsSession()
      await controller.startDecisions(session)
      calls(connection, "pick_choice", "c1", "completed", { askId: ASK_ID, choice: 1 })
      await settle()
      connection.emit({ type: "response.created" })
      connection.emit({
        type: "response.output_audio_transcript.delta",
        delta: "Okay, I",
      })
      connection.emit({ type: "response.done", response: { status: "cancelled" } })
      expect(controller.snapshot().transcript).toEqual([
        { who: "voice", text: "Okay, I" },
      ])
      calls(connection, "decide", "c2", "completed", { askId: ASK_ID })
      await settle()
      expect(session.acts).toHaveLength(1)
      expect(connection.outputs().at(-1)).toBe(
        "Read the choice back to the person before sending.",
      )
      connection.emit({ type: "response.created" })
      connection.emit({
        type: "response.output_audio_transcript.delta",
        delta: "Option A, sending.",
      })
      connection.emit({ type: "response.done", response: { status: "completed" } })
      calls(connection, "decide", "c3", "completed", { askId: ASK_ID })
      await settle()
      expect(session.acts.at(-1)).toEqual({
        kind: "send",
        askId: ASK_ID,
        grantId: decisionGrant.grantId,
      })
    })

    it("DVOICE-006: renews the lease while transport connect is still pending", async () => {
      let finishConnect!: (conn: RealtimeConnection) => void
      const { controller, connection, clock, renewCall } = setup({
        startDecisions: async () => decisionGrant,
        connect: () =>
          new Promise<RealtimeConnection>((resolve) => {
            finishConnect = resolve
          }),
      })
      const started = controller.startDecisions(new FakeDecisionsSession())
      await settle()
      await clock.advance(CALL_LEASE_RENEW_MS)
      await clock.advance(CALL_LEASE_RENEW_MS)
      expect(renewCall).toHaveBeenCalledTimes(2)
      finishConnect(connection)
      expect(await started).toBe("started")
      expect(controller.snapshot().phase).toBe("speaking")
      expect(connection.sent.some((event) => event.type === "response.create")).toBe(true)
    })
  })
})
