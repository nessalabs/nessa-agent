import type { Locator, Page } from "playwright"

export const SPEAK = "Speak"

interface FakeSpeech {
  words: { settled: string; open: string }
  heard: number
  opened: number
  refuse: boolean
  model: string
}

type SpeechWindow = Window & {
  __fakeHostSpeech: FakeSpeech
  __fakeHostSpeechModel: (state: object) => number
  __fakeHostDesktopInFront: (inFront: boolean) => void
  __evalMicrophones: MediaStreamTrack[]
}

export async function giveMicrophone(page: Page): Promise<void> {
  const give = () => {
    const shared = window as unknown as SpeechWindow
    shared.__evalMicrophones = []
    navigator.mediaDevices.getUserMedia = async () => {
      const context = new AudioContext()
      const tone = context.createOscillator()
      const microphone = context.createMediaStreamDestination()
      tone.connect(microphone)
      tone.start()
      shared.__evalMicrophones.push(...microphone.stream.getAudioTracks())
      return microphone.stream
    }
  }
  await page.addInitScript(give)
  await page.evaluate(give)
}

export const openMicrophones = (page: Page): Promise<number> =>
  page.evaluate(
    () =>
      (window as unknown as SpeechWindow).__evalMicrophones.filter(
        (track) => track.readyState === "live",
      ).length,
  )

export const say = (page: Page, settled: string, open = ""): Promise<void> =>
  page.evaluate(
    (words) => {
      const { __fakeHostSpeech: speech } = window as unknown as SpeechWindow
      speech.words = words
    },
    { settled, open },
  )

export const soundHeard = (page: Page): Promise<number> =>
  page.evaluate(() => (window as unknown as SpeechWindow).__fakeHostSpeech.heard)

export const refuseSpeech = (page: Page): Promise<void> =>
  page.evaluate(() => {
    const { __fakeHostSpeech: speech } = window as unknown as SpeechWindow
    speech.refuse = true
  })

export const speechModel = (page: Page, state: object): Promise<number> =>
  page.evaluate(
    (next) => (window as unknown as SpeechWindow).__fakeHostSpeechModel(next),
    state,
  )

export const hostModel = (page: Page): Promise<string> =>
  page.evaluate(() => (window as unknown as SpeechWindow).__fakeHostSpeech.model)

export const nessaInFront = (page: Page, inFront: boolean): Promise<void> =>
  page.evaluate(
    (next) => (window as unknown as SpeechWindow).__fakeHostDesktopInFront(next),
    inFront,
  )

export const microphoneIn = (dock: Locator): Locator =>
  dock.locator(".desktop-composer-microphone")

export const heardIn = (dock: Locator): Locator => dock.locator(".desktop-composer-heard")
