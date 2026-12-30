import { spokenInto, type SpokenMark } from "../../model/spoken-words"
import {
  draftOf,
  entry,
  sessionOf,
  speakingSession,
  without,
  type WorkspaceState,
} from "../workspace-state"
import { composerTextChanged } from "./sessions"

const revisionOf = (state: WorkspaceState, sessionId: string) =>
  entry(state.composerText, sessionId)?.revision ?? null

export function spokenMark(
  state: WorkspaceState,
  sessionId: string,
  at: number,
): SpokenMark {
  return { at, revision: revisionOf(state, sessionId) }
}

function placeOfWords(
  state: WorkspaceState,
  sessionId: string,
  mark: SpokenMark,
): number {
  return mark.revision === revisionOf(state, sessionId)
    ? mark.at
    : (entry(state.composerText, sessionId)?.text.length ?? 0)
}

export function wordsAt(state: WorkspaceState, sessionId: string): number | null {
  const speech = entry(state.composerSpeech, sessionId)
  return speech?.phase === "speaking" ? placeOfWords(state, sessionId, speech.mark) : null
}

export function undoneAt(state: WorkspaceState, sessionId: string): number | null {
  const speech = entry(state.composerSpeech, sessionId)
  return speech?.phase === "cancelled" &&
    speech.mark.revision === revisionOf(state, sessionId)
    ? speech.mark.at
    : null
}

function withWords(
  state: WorkspaceState,
  sessionId: string,
  mark: SpokenMark,
  words: string,
): WorkspaceState {
  const text = entry(state.composerText, sessionId)?.text ?? ""
  const at = placeOfWords(state, sessionId, mark)
  return composerTextChanged(state, { sessionId, text: spokenInto(text, at, words) })
}

export function speechBegan(
  state: WorkspaceState,
  { sessionId, mark }: { sessionId: string; mark: SpokenMark },
): WorkspaceState {
  const isKnown = draftOf(state, sessionId) ?? sessionOf(state, sessionId)
  if (!isKnown || speakingSession(state) !== null) return state
  return {
    ...state,
    composerSpeech: { ...state.composerSpeech, [sessionId]: { phase: "speaking", mark } },
  }
}

export function speechEnded(
  state: WorkspaceState,
  { sessionId, words }: { sessionId: string; words: string },
): WorkspaceState {
  const speech = entry(state.composerSpeech, sessionId)
  if (speech?.phase !== "speaking") return state
  return withWords(
    { ...state, composerSpeech: without(state.composerSpeech, sessionId) },
    sessionId,
    speech.mark,
    words,
  )
}

export function speechCancelled(
  state: WorkspaceState,
  { sessionId, words }: { sessionId: string; words: string },
): WorkspaceState {
  const speech = entry(state.composerSpeech, sessionId)
  if (speech?.phase !== "speaking") return state
  return {
    ...state,
    composerSpeech:
      words.trim() === ""
        ? without(state.composerSpeech, sessionId)
        : {
            ...state.composerSpeech,
            [sessionId]: {
              phase: "cancelled",
              mark: spokenMark(
                state,
                sessionId,
                placeOfWords(state, sessionId, speech.mark),
              ),
              words,
            },
          },
  }
}

export function speechRestored(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const speech = entry(state.composerSpeech, sessionId)
  if (speech?.phase !== "cancelled") return state
  const rest = { ...state, composerSpeech: without(state.composerSpeech, sessionId) }
  return speech.mark.revision === revisionOf(state, sessionId)
    ? withWords(rest, sessionId, speech.mark, speech.words)
    : rest
}
