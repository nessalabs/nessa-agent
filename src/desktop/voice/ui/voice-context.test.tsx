// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { VoiceCall } from "@nessa/client/internal"
import {
  TransportRefused,
  VoiceStartRefused,
  type CallCheck,
  type RealtimeConnection,
  type RealtimeEvent,
  type VoiceDecisionsSession,
} from "../application/ports"
import { VoiceController } from "../application/voice-controller"
import { useVoiceStartDecisions, VoiceProvider } from "./voice-context"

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
  private closedListener: () => void = () => {}
  send(_event: RealtimeEvent) {}
  onEvent(_listener: (event: RealtimeEvent) => void) {}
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
  close() {}
  drop() {
    this.closedListener()
  }
}

const session: VoiceDecisionsSession = {
  act: () => "opened",
  active: () => true,
}

let root: Root
let host: HTMLDivElement

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

function makeController(options: {
  startDecisionsCall?: () => Promise<VoiceCall>
  connect?: () => Promise<RealtimeConnection>
}) {
  return new VoiceController({
    gateway: {
      startCall: vi.fn(async () => grant),
      startDecisionsCall: vi.fn(options.startDecisionsCall ?? (async () => grant)),
      read: vi.fn(async () => ({ kind: "read" as const, text: "" })),
      renewCall: vi.fn(async () => 60_000),
      endCall: vi.fn(async () => {}),
    },
    transports: {
      webrtc: { connect: vi.fn(options.connect ?? (async () => new FakeConnection())) },
      scripted: { connect: vi.fn(options.connect ?? (async () => new FakeConnection())) },
    },
    window: { openBrowserTab: () => "opened", openPlace: async () => "opened" },
    conversations: () => ({
      recentTurns: () => "",
      send: async () => ({ result: "sent" as const, turn: "t1" }),
      stop: async () => "nothing_running",
      turnState: () => ({ kind: "open" as const }),
      onChange: () => () => {},
    }),
    timers: { setTimeout: () => 0, clearTimeout: () => {} },
  })
}

describe("VoiceProvider Decisions failures", () => {
  it("shows failure notice on microphone denial and dismisses cleanly", async () => {
    const controller = makeController({
      connect: async () => {
        throw new TransportRefused("Allow microphone access to talk.")
      },
    })
    let start!: (s: VoiceDecisionsSession) => Promise<unknown>
    function Probe() {
      const fn = useVoiceStartDecisions()
      if (fn) start = fn
      return null
    }
    await act(async () => {
      root.render(
        <VoiceProvider controller={controller}>
          <Probe />
        </VoiceProvider>,
      )
    })
    await act(async () => {
      await start(session)
    })
    const dialog = document.querySelector("[data-voice-ended]")
    expect(dialog).not.toBeNull()
    expect(dialog?.textContent).toContain("Couldn’t start the Decisions call")
    expect(dialog?.textContent).toContain("Allow microphone access to talk.")
    await act(async () => {
      document.querySelector<HTMLButtonElement>("[data-voice-ended-action='ok']")?.click()
    })
    expect(document.querySelector("[data-voice-ended]")).toBeNull()
  })

  it("offers Add key when Decisions call is refused for a rejected voice key", async () => {
    const controller = makeController({
      startDecisionsCall: async () => {
        throw new VoiceStartRefused("That voice key was rejected.", "key")
      },
    })
    let start!: (s: VoiceDecisionsSession) => Promise<unknown>
    function Probe() {
      const fn = useVoiceStartDecisions()
      if (fn) start = fn
      return null
    }
    await act(async () => {
      root.render(
        <VoiceProvider controller={controller}>
          <Probe />
        </VoiceProvider>,
      )
    })
    await act(async () => {
      await start(session)
    })
    const dialog = document.querySelector("[data-voice-ended]")
    expect(dialog?.textContent).toContain("That voice key was rejected.")
    expect(document.querySelector("[data-voice-fix='key']")).not.toBeNull()
  })

  it("offers Call again when an active Decisions call drops", async () => {
    const first = new FakeConnection()
    const second = new FakeConnection()
    const connect = vi.fn().mockResolvedValueOnce(first).mockResolvedValueOnce(second)
    const controller = makeController({ connect })
    let start!: (s: VoiceDecisionsSession) => Promise<unknown>
    function Probe() {
      const fn = useVoiceStartDecisions()
      if (fn) start = fn
      return null
    }
    await act(async () => {
      root.render(
        <VoiceProvider controller={controller}>
          <Probe />
        </VoiceProvider>,
      )
    })
    await act(async () => {
      await start(session)
    })
    await act(async () => {
      first.drop()
    })
    const dialog = document.querySelector("[data-voice-ended]")
    expect(dialog?.textContent).toContain("The Decisions call ended")
    expect(dialog?.textContent).toContain("The call dropped.")
    await act(async () => {
      document.querySelector<HTMLButtonElement>("[data-voice-fix='again']")?.click()
    })
    expect(connect).toHaveBeenCalledTimes(2)
  })
})
