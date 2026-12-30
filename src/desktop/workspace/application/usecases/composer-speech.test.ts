import { describe, expect, it } from "vitest"
import { listedWorkspace, testIndex } from "../../testing"
import { emptyTranscript, type TurnMessage } from "../../model/transcript"
import {
  entry,
  forgetSession,
  isSpeaking,
  letGoOfDrafts,
  speakingSession,
  type WorkspaceState,
} from "../workspace-state"
import {
  speechBegan,
  speechCancelled,
  speechEnded,
  speechRestored,
  spokenMark,
  undoneAt,
} from "./composer-speech"
import { composerImagesAdded, composerTextChanged, messageSent } from "./sessions"
import { indexLoaded, transcriptLoaded } from "./updates"

const SESSION = "c"

const start: WorkspaceState = transcriptLoaded(
  indexLoaded(listedWorkspace, { index: testIndex(), draftId: "unused", read: "r" }),
  { transcript: { ...emptyTranscript(SESSION), revision: 1 } },
)

const typed = (state: WorkspaceState, text: string, sessionId = SESSION) =>
  composerTextChanged(state, { sessionId, text })
const textOf = (state: WorkspaceState, sessionId = SESSION) =>
  entry(state.composerText, sessionId)?.text ?? ""
const begun = (state: WorkspaceState, at: number, sessionId = SESSION) =>
  speechBegan(state, { sessionId, mark: spokenMark(state, sessionId, at) })
const end = (state: WorkspaceState, words: string, sessionId = SESSION) =>
  speechEnded(state, { sessionId, words })
const cancel = (state: WorkspaceState, words: string) =>
  speechCancelled(state, { sessionId: SESSION, words })
const restore = (state: WorkspaceState) => speechRestored(state, { sessionId: SESSION })

function press(state: WorkspaceState): WorkspaceState {
  const draft = entry(state.composerText, SESSION)
  const message: TurnMessage = {
    id: "m",
    role: "user",
    at: 1,
    parts: [{ kind: "text", text: draft?.text ?? "" }],
    delivery: { state: "sending", model: { provider: "p", modelId: "m" } },
  }
  const images = entry(state.composerImages, SESSION) ?? []
  const selection = { draft, imageIds: images.map(({ id }) => id), quoteIds: [] }
  return messageSent(state, {
    sessionId: SESSION,
    message,
    initiator: "person",
    selection,
  })
}

describe("speaking into a draft", () => {
  it("puts the words at the cursor and ends in the same step", () => {
    const after = end(begun(typed(start, "Open the now"), 9), "Report.")
    expect(textOf(after)).toBe("Open the report now")
    expect(isSpeaking(after, SESSION)).toBe(false)
  })

  it("[DICTATE-001|unit|at-the-end-after-a-change] puts them at the end when the draft changed meanwhile", () => {
    const speaking = begun(typed(start, "Open"), 0)
    const after = end(typed(speaking, "Open this"), "Now.")
    expect(textOf(after)).toBe("Open this now.")
  })

  it("leaves the draft alone when nothing was said", () => {
    const before = typed(start, "Open")
    const after = end(begun(before, 4), "  ")
    expect(after.composerText).toBe(before.composerText)
    expect(speakingSession(after)).toBeNull()
  })

  it("speaks into one draft at a time, and only one it knows", () => {
    const speaking = begun(start, 0)
    expect(begun(speaking, 0)).toBe(speaking)
    expect(begun(speaking, 0, Object.keys(start.drafts)[0])).toBe(speaking)
    expect(begun(start, 0, "nobody")).toBe(start)
  })

  it("writes words only while speaking", () => {
    expect(end(start, "Late")).toBe(start)
    expect(cancel(start, "Late")).toBe(start)
    expect(restore(start)).toBe(start)
  })

  it("[DICTATE-001|unit|not-sent-while-speaking] does not send a draft that is being spoken into", () => {
    const speaking = begun(typed(start, "Open"), 4)
    expect(press(speaking)).toBe(speaking)
    const after = press(end(speaking, "This."))
    expect(entry(after.outbox, SESSION)).toHaveLength(1)
    expect(textOf(after)).toBe("")
  })

  it("[DICTATE-001|unit|undo-after-cancel] brings cancelled words back until the draft changes", () => {
    const cancelled = cancel(begun(typed(start, "Open now"), 4), "This.")
    expect(textOf(cancelled)).toBe("Open now")
    expect(textOf(restore(cancelled))).toBe("Open this now")
    const restored = restore(cancelled)
    expect(restore(restored)).toBe(restored)
    const newer = typed(cancelled, "Open it")
    expect(restore(newer)).toBe(newer)
    expect(textOf(restore(typed(cancelled, "")))).toBe("")
    expect(entry(cancel(begun(start, 0), " ").composerSpeech, SESSION)).toBeUndefined()
  })

  it("brings words back into an empty draft, but not after it was typed in and cleared", () => {
    const cancelled = cancel(begun(start, 0), "Hello.")
    expect(textOf(restore(cancelled))).toBe("Hello.")
    expect(textOf(restore(typed(typed(cancelled, "x"), "")))).toBe("")
  })

  it("does not bring cancelled words into the message after the one that was sent", () => {
    const image = { id: "i", name: "a.png", mimeType: "image/png", size: 1 }
    const attached = composerImagesAdded(start, {
      sessionId: SESSION,
      images: [{ ...image, kind: "image", url: "blob:a" }],
    })
    const cancelled = cancel(begun(attached, 0), "Hello.")
    expect(undoneAt(cancelled, SESSION)).toBe(0)
    const sent = press(cancelled)
    expect(entry(sent.outbox, SESSION)).toHaveLength(1)
    expect(undoneAt(sent, SESSION)).toBeNull()
    expect(textOf(restore(sent))).toBe("")
  })

  it("goes with its chat", () => {
    expect(speakingSession(forgetSession(begun(start, 0), SESSION))).toBeNull()
    const [draft] = Object.keys(start.drafts)
    if (draft === undefined) return
    const speaking = begun(start, 0, draft)
    expect(speakingSession(speaking)).toBe(draft)
    expect(speakingSession(letGoOfDrafts(speaking, [draft]))).toBeNull()
  })
})
