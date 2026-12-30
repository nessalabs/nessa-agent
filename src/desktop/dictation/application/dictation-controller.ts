import {
  allWords,
  dictationNotice,
  modelProblem,
  nothingHeard,
  type DictationPhase,
  type DictationProblem,
  type HeardWords,
  type SpeechModelState,
} from "../model/dictation"
import {
  noSound,
  SHORTEST_PART,
  takeSound,
  withSound,
  type SoundQueue,
} from "../model/sound"
import {
  MicrophoneClosed,
  ModelGone,
  type DictationDependencies,
  type OpenMicrophone,
  type SpokenDraft,
} from "./ports"

const ANSWER_TIMEOUT_MS = 20_000
const SILENCE_MS = 120_000

export interface DictationSnapshot {
  readonly phase: DictationPhase
  readonly sessionId: string | null
  readonly heard: HeardWords
  readonly startedAt: number
  readonly model: SpeechModelState | null
}

interface Attempt {
  readonly token: string
  readonly sessionId: string
  readonly mark: SpokenDraft
  readonly asking: AbortController
  microphone: OpenMicrophone | null
  opened: Promise<void> | null
  queue: SoundQueue
  answering: Promise<void> | null
}

export class DictationController {
  private attempt: Attempt | null = null
  private phase: DictationPhase = "idle"
  private heard: HeardWords = nothingHeard
  private startedAt = 0
  private model: SpeechModelState | null = null
  private modelVersion = 0
  private loudness = 0
  private silence: unknown = null
  private readonly onScreen = new Map<string, number>()
  private readonly listeners = new Set<() => void>()
  private shown: DictationSnapshot

  constructor(private readonly dependencies: DictationDependencies) {
    this.shown = this.drawn()
    dependencies.speech.onModel((state) => this.modelTold(state))
    dependencies.drafts.onChange(() => this.draftsChanged())
    void this.readModel()
  }

  snapshot(): DictationSnapshot {
    return this.shown
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  level(): number {
    return this.loudness
  }

  press(sessionId: string, at: number): void {
    if (this.attempt) return
    const attempt: Attempt = {
      token: this.dependencies.newToken(),
      sessionId,
      mark: this.dependencies.drafts.mark(sessionId, at),
      asking: new AbortController(),
      microphone: null,
      opened: null,
      queue: noSound,
      answering: null,
    }
    this.attempt = attempt
    this.heard = nothingHeard
    if (this.model?.kind === "ready") void this.ask(attempt)
    else void this.getModel(attempt)
  }

  done(): void {
    const { attempt } = this
    if (attempt && this.phase === "listening") void this.finish(attempt)
  }

  cancel(): void {
    const { attempt, phase } = this
    if (!attempt) return
    if (phase === "getting") {
      this.retire(attempt)
      void this.dependencies.speech
        .cancelModel()
        .catch((error: unknown) => console.warn("Speech: not cancelled", error))
      return
    }
    const sessionId = this.dependencies.drafts.speaking()
    const words = allWords(this.heard)
    this.retire(attempt)
    if (sessionId !== null) this.dependencies.drafts.cancel(sessionId, words)
  }

  show(sessionId: string): () => void {
    this.onScreen.set(sessionId, (this.onScreen.get(sessionId) ?? 0) + 1)
    let shown = true
    return () => {
      if (!shown) return
      shown = false
      const left = (this.onScreen.get(sessionId) ?? 1) - 1
      if (left > 0) this.onScreen.set(sessionId, left)
      else this.onScreen.delete(sessionId)
      this.dependencies.timers.setTimeout(() => this.leftScreen(sessionId), 0)
    }
  }

  private leftScreen(sessionId: string): void {
    const { attempt } = this
    const isWaiting = this.phase === "getting" || this.phase === "asking"
    if (attempt?.sessionId !== sessionId || !isWaiting) return
    if (!this.onScreen.has(sessionId)) this.retire(attempt)
  }

  private drawn(): DictationSnapshot {
    const speaking = this.attempt ? this.dependencies.drafts.speaking() : null
    return {
      phase: this.phase,
      sessionId: speaking ?? this.attempt?.sessionId ?? null,
      heard: this.heard,
      startedAt: this.startedAt,
      model: this.model,
    }
  }

  private changed(phase: DictationPhase = this.phase): void {
    this.phase = phase
    this.shown = this.drawn()
    for (const listener of [...this.listeners]) listener()
  }

  private isLive(attempt: Attempt): boolean {
    return this.attempt === attempt
  }

  private retire(attempt: Attempt): void {
    if (!this.isLive(attempt)) return
    this.attempt = null
    this.loudness = 0
    this.heard = nothingHeard
    this.dependencies.timers.clearTimeout(this.silence)
    attempt.asking.abort()
    if (attempt.microphone?.close() === false) this.tell("microphone-still-on", false)
    if (attempt.opened)
      void this.dependencies.speech
        .stop(attempt.token)
        .catch((error: unknown) => console.warn("Speech: not stopped", error))
    this.changed("idle")
  }

  private fail(attempt: Attempt, problem: DictationProblem): void {
    if (!this.isLive(attempt)) return
    const sessionId = this.dependencies.drafts.speaking()
    const words = allWords(this.heard)
    this.retire(attempt)
    if (sessionId !== null) this.dependencies.drafts.end(sessionId, words)
    this.tell(problem, words !== "")
  }

  private tell(problem: DictationProblem, kept: boolean): void {
    this.dependencies.tell(dictationNotice(problem, kept))
  }

  private modelTold(state: SpeechModelState): void {
    this.modelVersion += 1
    this.model = state
    this.changed()
    const { attempt } = this
    if (!attempt || this.phase !== "getting") return
    if (state.kind === "ready") void this.ask(attempt)
    else if (state.kind === "missing") this.fail(attempt, modelProblem(state.problem))
  }

  private async readModel(): Promise<void> {
    const version = this.modelVersion
    try {
      const state = await this.dependencies.speech.readModel()
      if (version === this.modelVersion) this.modelTold(state)
    } catch (error) {
      console.warn("Speech: its model could not be read", error)
    }
  }

  private async getModel(attempt: Attempt): Promise<void> {
    this.changed("getting")
    const version = this.modelVersion
    try {
      const state = await this.dependencies.speech.getModel()
      if (version === this.modelVersion) this.modelTold(state)
    } catch (error) {
      console.warn("Speech: its model could not be asked for", error)
      this.fail(attempt, "model-unreachable")
    }
  }

  private async ask(attempt: Attempt): Promise<void> {
    const { microphone, speech, drafts, timers } = this.dependencies
    this.changed("asking")
    attempt.opened = speech.open(attempt.token)
    attempt.opened.catch((error: unknown) => this.notHeard(attempt, error))
    try {
      const opened = await microphone.open(attempt.asking.signal, {
        sound: (part, level) => this.sounded(attempt, part, level),
        ended: () => this.fail(attempt, "microphone-stopped"),
      })
      if (!this.isLive(attempt)) {
        opened.close()
        return
      }
      attempt.microphone = opened
    } catch (error) {
      if (!this.isLive(attempt)) return
      const isBusy = error instanceof MicrophoneClosed && error.reason === "busy"
      return this.fail(attempt, isBusy ? "microphone-busy" : "microphone-refused")
    }
    if (!drafts.begin(attempt.sessionId, attempt.mark)) return this.retire(attempt)
    this.startedAt = timers.now()
    this.changed("listening")
    this.waitForSilence(attempt)
    this.listen(attempt)
  }

  private sounded(attempt: Attempt, part: Int16Array, level: number): void {
    if (!this.isLive(attempt) || this.phase === "finishing") return
    this.loudness = level
    attempt.queue = withSound(attempt.queue, part)
    this.listen(attempt)
  }

  private listen(attempt: Attempt): void {
    if (!this.isLive(attempt) || this.phase !== "listening") return
    if (attempt.answering || attempt.queue.samples < SHORTEST_PART) return
    attempt.answering = this.hearPart(attempt).then(
      () => {
        attempt.answering = null
        this.listen(attempt)
      },
      (error: unknown) => {
        attempt.answering = null
        this.notHeard(attempt, error)
      },
    )
  }

  private async hearPart(attempt: Attempt): Promise<void> {
    const { part, rest } = takeSound(attempt.queue)
    attempt.queue = rest
    await attempt.opened
    if (!this.isLive(attempt)) return
    const heard = await this.answered(this.dependencies.speech.hear(attempt.token, part))
    this.hears(attempt, heard)
  }

  private hears(attempt: Attempt, heard: HeardWords): void {
    if (!this.isLive(attempt)) return
    if (allWords(heard) === allWords(this.heard)) return
    this.heard = heard
    if (this.phase === "listening") this.waitForSilence(attempt)
    this.changed()
  }

  private waitForSilence(attempt: Attempt): void {
    const { timers } = this.dependencies
    timers.clearTimeout(this.silence)
    this.silence = timers.setTimeout(() => {
      if (this.isLive(attempt)) this.done()
    }, SILENCE_MS)
  }

  private async finish(attempt: Attempt): Promise<void> {
    const { drafts, speech, timers } = this.dependencies
    timers.clearTimeout(this.silence)
    this.loudness = 0
    const isReleased = attempt.microphone?.close() !== false
    attempt.microphone = null
    if (!isReleased) return this.fail(attempt, "microphone-still-on")
    this.changed("finishing")
    try {
      await attempt.answering
      while (this.isLive(attempt)) {
        const { part, rest } = takeSound(attempt.queue)
        if (rest.samples > 0) {
          await this.hearPart(attempt)
          continue
        }
        attempt.queue = rest
        await attempt.opened
        if (!this.isLive(attempt)) return
        const heard = await this.answered(speech.finish(attempt.token, part))
        if (!this.isLive(attempt)) return
        const sessionId = drafts.speaking()
        this.retire(attempt)
        if (sessionId !== null) drafts.end(sessionId, allWords(heard))
      }
    } catch (error) {
      this.notHeard(attempt, error)
    }
  }

  private notHeard(attempt: Attempt, error: unknown): void {
    if (!this.isLive(attempt)) return
    console.warn("Speech: it was not heard", error)
    const isGone = error instanceof ModelGone
    this.fail(attempt, isGone ? "model-damaged" : "not-heard")
    if (isGone) void this.readModel()
  }

  private answered(asked: Promise<HeardWords>): Promise<HeardWords> {
    const { timers } = this.dependencies
    return new Promise((resolve, reject) => {
      const timer = timers.setTimeout(
        () => reject(new Error("no answer in time")),
        ANSWER_TIMEOUT_MS,
      )
      asked.then(resolve, reject).finally(() => timers.clearTimeout(timer))
    })
  }

  private draftsChanged(): void {
    const { attempt, phase } = this
    if (!attempt || (phase !== "listening" && phase !== "finishing")) return
    const speaking = this.dependencies.drafts.speaking()
    if (speaking === null) this.retire(attempt)
    else if (speaking !== this.shown.sessionId) this.changed()
  }
}
