import type { MicrophoneRefusal } from "../../capture"
import type {
  DictationNotice,
  DictationProblem,
  HeardWords,
  ToldModel,
} from "../model/dictation"

export interface SpeechEngine {
  readModel(): Promise<ToldModel>
  getModel(): Promise<ToldModel>
  cancelModel(): Promise<void>
  onModel(handler: (told: ToldModel) => void): () => void
  open(token: string): Promise<void>
  hear(token: string, sound: Int16Array): Promise<HeardWords>
  finish(token: string, sound: Int16Array): Promise<HeardWords>
  stop(token: string): Promise<void>
}

export class ModelGone extends Error {}

export class MicrophoneClosed extends Error {
  constructor(readonly reason: "busy" | MicrophoneRefusal) {
    super(reason)
  }
}

export interface OpenMicrophone {
  finish(): { readonly isReleased: boolean; readonly rest: Promise<void> }
  close(): void
}

export interface DictationMicrophone {
  open(
    signal: AbortSignal,
    heard: {
      readonly sound: (part: Int16Array, level: number) => void
      readonly ended: () => void
    },
  ): Promise<OpenMicrophone>
}

export interface SpokenDraft {
  readonly at: number
  readonly revision: number | null
}

export interface DictationDrafts {
  mark(sessionId: string, at: number): SpokenDraft
  begin(sessionId: string, mark: SpokenDraft): boolean
  speaking(): string | null
  end(sessionId: string, words: string): void
  cancel(sessionId: string, words: string): void
  onChange(listener: () => void): () => void
}

export interface DictationTimers {
  now(): number
  setTimeout(run: () => void, ms: number): unknown
  clearTimeout(handle: unknown): void
}

export interface Hearing {
  readonly speech: SpeechEngine
  readonly microphone: DictationMicrophone
}

export interface DictationDependencies extends Hearing {
  readonly drafts: DictationDrafts
  readonly timers: DictationTimers
  readonly newToken: () => string
  readonly tell: (notice: DictationNotice, problem: DictationProblem) => void
}
