import {
  callPicture,
  callPressed,
  samePicture,
  type CallPicture,
  type CallPress,
} from "../model/call-pill"
import type { VoiceSnapshot } from "./voice-controller"

export interface CallPillHost {
  set(picture: CallPicture | null, chatShown: boolean): Promise<void>
  onPress(handler: (press: CallPress) => void): () => void
}

export interface PillCall {
  snapshot(): VoiceSnapshot
  chatShown(): boolean
  subscribe(listener: () => void): () => void
  end(): void
  setMicrophone(on: boolean): void
  setSpeaker(on: boolean): void
  pause(): void
  resume(): Promise<void>
}

export interface PillView {
  readonly picture: CallPicture
  readonly chatShown: boolean
}

export interface PillSource {
  view(): PillView | null
  press(press: CallPress): void
  subscribe(listener: () => void): () => void
}

export interface CallOnPill {
  readonly call: PillCall
  readonly title: (sessionId: string) => string | null
  readonly onTitles: (listener: () => void) => () => void
  readonly showChat: (sessionId: string) => void
}

export function callOnPill({ call, title, onTitles, showChat }: CallOnPill): PillSource {
  return {
    view: () => {
      const snapshot = call.snapshot()
      const named =
        snapshot.sessionId === null
          ? snapshot.decisionsCall
            ? "Decisions"
            : ""
          : (title(snapshot.sessionId) ?? "")
      const picture = callPicture(snapshot, named)
      return picture && { picture, chatShown: call.chatShown() }
    },
    press: (press) => {
      const asked = callPressed(press)
      const sessionId = call.snapshot().sessionId
      switch (asked?.kind) {
        case "end":
          return call.end()
        case "microphone":
          return call.setMicrophone(asked.on)
        case "speaker":
          return call.setSpeaker(asked.on)
        case "pause":
          return call.pause()
        case "resume":
          return void call.resume()
        case "show":
          if (sessionId !== null) showChat(sessionId)
      }
    },
    subscribe: (listener) => {
      const stops = [call.subscribe(listener), onTitles(listener)]
      return () => stops.forEach((stop) => stop())
    },
  }
}

function sameView(a: PillView | null, b: PillView | null): boolean {
  return (
    samePicture(a?.picture ?? null, b?.picture ?? null) && a?.chatShown === b?.chatShown
  )
}

export function followWithPill(
  pill: CallPillHost,
  sources: readonly PillSource[],
): () => void {
  let told: PillView | null | "unknown" = null
  let sending: Promise<void> = Promise.resolve()
  const shown = () => {
    for (const source of sources) {
      const view = source.view()
      if (view) return { source, view }
    }
    return null
  }
  const tell = (wanted: PillView | null) => {
    told = wanted
    sending = sending
      .then(() => pill.set(wanted?.picture ?? null, wanted?.chatShown ?? false))
      .catch((error: unknown) => {
        console.warn("Voice: the call pill is out of reach", error)
        if (told === wanted) told = "unknown"
      })
  }
  const sync = () => {
    const wanted = shown()?.view ?? null
    if (told === "unknown" || !sameView(told, wanted)) tell(wanted)
  }
  const stops = [
    ...sources.map((source) => source.subscribe(sync)),
    pill.onPress((press) => shown()?.source.press(press)),
  ]
  sync()
  return () => {
    for (const stop of stops) stop()
    if (told !== null) tell(null)
  }
}
