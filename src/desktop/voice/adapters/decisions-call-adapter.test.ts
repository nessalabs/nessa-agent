import { describe, expect, it, vi } from "vitest"
import type { VoiceCall } from "@nessa/client/internal"
import type { CallCheck, RealtimeConnection, RealtimeEvent } from "../application/ports"
import { VoiceController } from "../application/voice-controller"
import { voiceDecisionBrief } from "../../workspace/model/decisions-call"
import { voiceDecisionsCallAdapter } from "./decisions-call-adapter"

const grant: VoiceCall = {
  transport: "scripted",
  callUrl: "ws://127.0.0.1:1/realtime",
  clientSecret: "ek_1",
  expiresAtMs: 60_000,
  model: "gpt-realtime",
  grantId: "11111111-1111-4111-8111-111111111111",
  leaseExpiresAtMs: 60_000,
}

class FakeConnection implements RealtimeConnection {
  readonly sent: RealtimeEvent[] = []
  closed = false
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
    return { input: 0, output: 0 }
  }
  setMicrophone() {}
  setSpeaker() {}
  check(): Promise<CallCheck> {
    return Promise.resolve({
      answered: true,
      microphoneLive: true,
      audioSent: true,
      microphoneSound: true,
    })
  }
  close() {
    this.closed = true
    this.closedListener()
  }
  emit(event: RealtimeEvent) {
    this.listener(event)
  }
  told(): string[] {
    return this.sent.flatMap((event) => {
      const item = event.item as
        { type?: string; content?: { text?: string }[] } | undefined
      return event.type === "conversation.item.create" && item?.type === "message"
        ? [item.content?.[0]?.text ?? ""]
        : []
    })
  }
}

describe("voiceDecisionsCallAdapter", () => {
  it("projects VoiceController state, stamps elapsed startedAtMs, and forwards acts and notices", async () => {
    const connection = new FakeConnection()
    let now = 5_000
    const controller = new VoiceController({
      gateway: {
        startCall: vi.fn(async () => grant),
        startDecisionsCall: vi.fn(async () => grant),
        read: vi.fn(async () => ({ kind: "read" as const, text: "" })),
        renewCall: vi.fn(async () => 60_000),
        endCall: vi.fn(async () => {}),
      },
      transports: {
        webrtc: { connect: vi.fn(async () => connection) },
        scripted: { connect: vi.fn(async () => connection) },
      },
      window: { openBrowserTab: () => "opened", openPlace: async () => "opened" },
      conversations: () => ({
        recentTurns: () => "",
        send: async () => ({ result: "sent" as const, turn: "t1" }),
        stop: async () => "nothing_running",
        turnState: () => ({ kind: "open" as const }),
        onChange: () => () => {},
      }),
      timers: {
        setTimeout: () => 0,
        clearTimeout: () => {},
      },
    })
    const source = voiceDecisionsCallAdapter({
      controller,
      elapsed: () => now,
    })
    const seen: unknown[] = []
    source.onAct((act) => {
      seen.push(act)
      return "opened"
    })
    expect(source.read()).toEqual({ phase: "idle", lines: [] })
    expect(await source.start()).toBe("started")
    expect(source.read()).toEqual({
      phase: "speaking",
      startedAtMs: 5_000,
      lines: [],
    })
    now = 9_000
    expect(source.read().startedAtMs).toBe(5_000)

    const askId = "a".repeat(32)
    connection.emit({
      type: "response.done",
      response: {
        status: "completed",
        output: [
          {
            type: "function_call",
            name: "open_decision",
            call_id: "c1",
            arguments: JSON.stringify({ askId }),
          },
        ],
      },
    })
    expect(seen).toEqual([{ kind: "open", askId }])

    const brief = voiceDecisionBrief({
      title: "Payments migration",
      ask: {
        askId,
        question: "Drop legacy table now?",
        recommended: 0,
        reason: "Keeps rollback safe",
        choices: [
          { label: "Keep for a week", consequence: "Extra storage", undo: "easy" },
          { label: "Drop now", consequence: "Permanent data loss", undo: "no" },
        ],
        assumptions: [{ text: "No readers left", basis: "guess" }],
      },
    })
    source.tell({ kind: "showing", askId, question: "Pick a queue?" })
    source.tell({ kind: "added", askId, question: "Drop legacy table now?", brief })
    source.tell({ kind: "answered-elsewhere", askId, question: "Pick a queue?" })
    expect(connection.told()).toEqual([
      `Now showing: Pick a queue? [askId: ${askId}]`,
      `New decision [askId: ${askId}]:\n${brief}`,
      `Answered elsewhere: Pick a queue? [askId: ${askId}]`,
    ])
    expect(brief).toContain(
      "1. Keep for a week [recommended, undo: easy] — Extra storage",
    )
    expect(brief).toContain("2. Drop now [undo: no] — Permanent data loss")
    expect(brief).toContain("[guess] No readers left")

    source.end()
    expect(source.read()).toEqual({ phase: "idle", lines: [] })
  })
})
