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

export interface CallPillDependencies {
  readonly call: PillCall
  readonly pill: CallPillHost
  readonly title: (sessionId: string) => string | null
  readonly onTitles: (listener: () => void) => () => void
  readonly showChat: (sessionId: string) => void
}

interface Told {
  readonly picture: CallPicture | null
  readonly chatShown: boolean
}

export function followCallWithPill(dependencies: CallPillDependencies): () => void {
  const { call, pill } = dependencies
  let told: Told | "unknown" = { picture: null, chatShown: false }
  let sending: Promise<void> = Promise.resolve()
  const tell = (wanted: Told) => {
    told = wanted
    sending = sending
      .then(() => pill.set(wanted.picture, wanted.chatShown))
      .catch((error: unknown) => {
        console.warn("Voice: the call pill is out of reach", error)
        if (told === wanted) told = "unknown"
      })
  }
  const sync = () => {
    const snapshot = call.snapshot()
    const title =
      snapshot.sessionId === null
        ? snapshot.decisionsCall
          ? "Decisions"
          : ""
        : (dependencies.title(snapshot.sessionId) ?? "")
    const picture = callPicture(snapshot, title)
    const wanted: Told = { picture, chatShown: picture !== null && call.chatShown() }
    if (
      told !== "unknown" &&
      samePicture(told.picture, wanted.picture) &&
      told.chatShown === wanted.chatShown
    )
      return
    tell(wanted)
  }
  const stops = [
    call.subscribe(sync),
    dependencies.onTitles(sync),
    pill.onPress((press) => {
      const asked = callPressed(press)
      const sessionId = call.snapshot().sessionId
      switch (asked.kind) {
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
          if (sessionId !== null) dependencies.showChat(sessionId)
      }
    }),
  ]
  sync()
  return () => {
    for (const stop of stops) stop()
    if (told === "unknown" || told.picture !== null)
      tell({ picture: null, chatShown: false })
  }
}
