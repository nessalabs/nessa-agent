import type { VoiceSnapshot } from "./voice-controller"

export interface ChatCall {
  snapshot(): VoiceSnapshot
  subscribe(listener: () => void): () => void
  end(): void
}

export interface CallChatDependencies {
  readonly call: ChatCall
  readonly hold: (sessionId: string | null) => void
  readonly has: (sessionId: string) => boolean
  readonly onChats: (listener: () => void) => () => void
}

function talkedTo(snapshot: VoiceSnapshot): string | null {
  switch (snapshot.phase) {
    case "connecting":
    case "listening":
    case "working":
    case "speaking":
    case "paused":
      return snapshot.sessionId
    case "idle":
    case "failed":
    case "dropped":
      return null
  }
}

export function keepCallChat(dependencies: CallChatDependencies): () => void {
  const { call } = dependencies
  let held: string | null = null
  const sync = () => {
    const wanted = talkedTo(call.snapshot())
    if (wanted !== null && !dependencies.has(wanted)) {
      call.end()
      return
    }
    if (wanted === held) return
    held = wanted
    dependencies.hold(wanted)
  }
  const stops = [call.subscribe(sync), dependencies.onChats(sync)]
  sync()
  return () => {
    for (const stop of stops) stop()
    if (held !== null) dependencies.hold(null)
  }
}
