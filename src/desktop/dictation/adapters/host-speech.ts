import {
  cancelSpeechModel,
  finishSpeech,
  getSpeechModel,
  hearSpeech,
  onSpeechModel,
  openSpeech,
  readSpeechModel,
  stopSpeech,
} from "../../../host"
import type {
  HeardWords,
  NotFetched,
  SpeechModelState,
  ToldModel,
} from "../model/dictation"
import { ModelGone, type SpeechEngine } from "../application/ports"

const problems: readonly NotFetched[] = ["unreachable", "damaged", "not-written"]

const fieldsOf = (value: unknown): Record<string, unknown> =>
  typeof value === "object" && value !== null ? { ...value } : {}

function modelStateOf(value: unknown): SpeechModelState {
  const { kind, problem, received, total } = fieldsOf(value)
  if (kind === "ready") return { kind }
  if (kind === "getting" && typeof received === "number" && typeof total === "number")
    return { kind, received, total }
  if (kind === "missing")
    return { kind, problem: problems.find((each) => each === problem) ?? null }
  throw new Error("the host answered with an unknown speech model state")
}

export function toldModelOf(value: unknown): ToldModel {
  const { order } = fieldsOf(value)
  if (typeof order !== "number")
    throw new Error("the host told a speech model state without its order")
  return { order, state: modelStateOf(value) }
}

export function heardWordsOf(value: unknown): HeardWords {
  const { settled, open } = fieldsOf(value)
  if (typeof settled !== "string" || typeof open !== "string")
    throw new Error("the host answered with something other than words")
  return { settled, open }
}

function refused(error: unknown): never {
  if (error === "no-model") throw new ModelGone()
  throw error instanceof Error ? error : new Error(String(error))
}

export function soundBytes(sound: Int16Array): Uint8Array {
  const bytes = new Uint8Array(sound.length * 2)
  const view = new DataView(bytes.buffer)
  sound.forEach((sample, index) => view.setInt16(index * 2, sample, true))
  return bytes
}

export const hostSpeech: SpeechEngine = {
  readModel: async () => toldModelOf(await readSpeechModel()),
  getModel: async () => toldModelOf(await getSpeechModel()),
  cancelModel: () => cancelSpeechModel(),
  onModel: (handler) => {
    let stop: (() => void) | null = null
    let stopped = false
    onSpeechModel((state) => handler(toldModelOf(state))).then(
      (unlisten) => (stopped ? unlisten() : (stop = unlisten)),
      (error: unknown) => console.warn("Speech: its model is not followed", error),
    )
    return () => {
      stopped = true
      stop?.()
    }
  },
  open: (token) => openSpeech(token).catch(refused),
  hear: async (token, sound) =>
    heardWordsOf(await hearSpeech(token, soundBytes(sound)).catch(refused)),
  finish: async (token, sound) =>
    heardWordsOf(await finishSpeech(token, soundBytes(sound)).catch(refused)),
  stop: (token) => stopSpeech(token),
}
