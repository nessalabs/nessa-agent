import { knownToSource } from "../../model/revision"
import { atWork } from "../../model/transcript"
import type { WorkspaceFailureReason } from "../../model/failure"
import {
  defaultAccess,
  settledBy,
  shownAccess,
  type AccessChoice,
  type AccessMode,
  type SessionAccess,
} from "../../model/access"
import {
  channelOf,
  draftOf,
  entry,
  sessionOf,
  without,
  type WorkspaceState,
} from "../workspace-state"

type Change = { sessionId: string; mode: AccessMode }

export function accessAskedOfSource(state: WorkspaceState, sessionId: string): boolean {
  if (draftOf(state, sessionId)) return false
  const session = sessionOf(state, sessionId)
  return session !== undefined && knownToSource(session)
}

export function accessOf(
  state: WorkspaceState,
  sessionId: string,
): {
  readonly mode: AccessMode
  readonly source: SessionAccess | undefined
  readonly choice: AccessChoice | undefined
} {
  const source = entry(state.transcripts, sessionId)?.access
  const choice = entry(state.accessChoices, sessionId)
  const starting = accessAskedOfSource(state, sessionId)
    ? undefined
    : startingAccessOf(state, sessionId)
  return { mode: shownAccess(source, choice, starting?.mode), source, choice }
}

function startingAccessOf(
  state: WorkspaceState,
  sessionId: string,
): { readonly mode: AccessMode; readonly by: "channel" | "window" } {
  const channelId = (draftOf(state, sessionId) ?? sessionOf(state, sessionId))?.channelId
  const channel = channelId === undefined ? undefined : channelOf(state, channelId)
  const own = channel?.defaults?.access ?? channel?.access
  return own !== undefined && own !== defaultAccess
    ? { mode: own, by: "channel" }
    : { mode: state.startingAccess, by: "window" }
}

export function accessToStart(
  state: WorkspaceState,
  sessionId: string,
): { readonly mode: AccessMode; readonly by: "person" | "window" } | undefined {
  const choice = entry(state.accessChoices, sessionId)
  if (choice?.state === "chosen") return { mode: choice.mode, by: "person" }
  const starting = startingAccessOf(state, sessionId)
  return starting.by === "window" && starting.mode !== defaultAccess
    ? { mode: starting.mode, by: "window" }
    : undefined
}

export function startingAccessSet(
  state: WorkspaceState,
  { mode }: { mode: AccessMode },
): WorkspaceState {
  return state.startingAccess === mode ? state : { ...state, startingAccess: mode }
}

function withChoice(
  state: WorkspaceState,
  sessionId: string,
  choice: AccessChoice | undefined,
): WorkspaceState {
  const held = entry(state.accessChoices, sessionId)
  if (held === choice) return state
  return {
    ...state,
    accessChoices: choice
      ? { ...state.accessChoices, [sessionId]: choice }
      : without(state.accessChoices, sessionId),
    confirmedAsk:
      choice?.state === "chosen" || choice?.state === "changing"
        ? without(state.confirmedAsk, sessionId)
        : state.confirmedAsk,
  }
}

export function accessChosen(
  state: WorkspaceState,
  { sessionId, mode }: Change,
): WorkspaceState {
  if (accessAskedOfSource(state, sessionId)) return state
  if (!draftOf(state, sessionId) && !sessionOf(state, sessionId)) return state
  return withChoice(state, sessionId, { mode, state: "chosen" })
}

export function pendingAccess(
  state: WorkspaceState,
): readonly { readonly sessionId: string; readonly mode: AccessMode }[] {
  return Object.keys(state.accessChoices).flatMap((sessionId) => {
    const choice = entry(state.accessChoices, sessionId)
    const transcript = entry(state.transcripts, sessionId)
    return choice?.state === "pending" &&
      transcript &&
      (choice.after === undefined ||
        (!atWork(transcript) && transcript.revision > choice.after))
      ? [{ sessionId, mode: choice.mode }]
      : []
  })
}

export function accessCaptured(
  state: WorkspaceState,
  { sessionId, mode }: Change,
): WorkspaceState {
  const held = entry(state.accessChoices, sessionId)
  if (held?.state !== "chosen" || held.mode !== mode || held.captured) return state
  return withChoice(state, sessionId, { mode, state: "chosen", captured: true })
}

export function accessChoiceDropped(
  state: WorkspaceState,
  { sessionId }: { readonly sessionId: string },
): WorkspaceState {
  if (entry(state.accessChoices, sessionId) === undefined) return state
  return { ...state, accessChoices: without(state.accessChoices, sessionId) }
}

export function accessChanging(
  state: WorkspaceState,
  { sessionId, mode }: Change,
): WorkspaceState {
  if (!accessAskedOfSource(state, sessionId)) return state
  return withChoice(state, sessionId, { mode, state: "changing" })
}

export function accessQueued(
  state: WorkspaceState,
  { sessionId, mode }: Change,
): WorkspaceState {
  const held = entry(state.accessChoices, sessionId)
  if (held?.state !== "changing") return state
  return withChoice(
    state,
    sessionId,
    held.mode === mode
      ? { mode, state: "changing" }
      : { mode: held.mode, state: "changing", next: mode },
  )
}

export function accessTaken(
  state: WorkspaceState,
  { sessionId, mode }: Change,
): WorkspaceState {
  const held = entry(state.accessChoices, sessionId)
  if (held?.state !== "changing" || held.mode !== mode) return state
  if (held.next !== undefined)
    return withChoice(state, sessionId, { mode: held.next, state: "pending" })
  const taken: AccessChoice = { mode, state: "taken" }
  const transcript = entry(state.transcripts, sessionId)
  return withChoice(state, sessionId, transcript ? settledBy(taken, transcript) : taken)
}

export function accessRefused(
  state: WorkspaceState,
  {
    sessionId,
    mode,
    reason,
    code,
    requeue,
  }: Change & { reason: WorkspaceFailureReason; code?: string; requeue?: boolean },
): WorkspaceState {
  const held = entry(state.accessChoices, sessionId)
  if (held?.state !== "changing" || held.mode !== mode) return state
  if (held.next !== undefined)
    return withChoice(state, sessionId, { mode: held.next, state: "pending" })
  const transcript = entry(state.transcripts, sessionId)
  const turnCaused =
    code === "turn_running" ||
    (code === "approval_mode_not_applied" &&
      transcript !== undefined &&
      atWork(transcript))
  if (requeue && turnCaused)
    return withChoice(state, sessionId, {
      mode,
      state: "pending",
      after: transcript?.revision ?? 0,
    })
  return withChoice(state, sessionId, {
    mode,
    state: "refused",
    reason,
    ...(code === undefined ? {} : { code }),
  })
}
