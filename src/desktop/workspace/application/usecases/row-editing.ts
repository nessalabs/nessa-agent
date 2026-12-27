import { sessionOf, type WorkspaceState } from "../workspace-state"

export function renameStarted(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  const session = sessionOf(state, sessionId)
  return session ? { ...state, renaming: { sessionId, draft: session.title } } : state
}

export function renameDrafted(
  state: WorkspaceState,
  { sessionId, draft }: { sessionId: string; draft: string },
): WorkspaceState {
  return state.renaming?.sessionId === sessionId
    ? { ...state, renaming: { sessionId, draft } }
    : state
}

export function renameEnded(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  return state.renaming?.sessionId === sessionId ? { ...state, renaming: null } : state
}

export function deleteAsked(
  state: WorkspaceState,
  { sessionId }: { sessionId: string },
): WorkspaceState {
  return sessionOf(state, sessionId) ? { ...state, deleteAsked: sessionId } : state
}

export function deleteClosed(state: WorkspaceState): WorkspaceState {
  return state.deleteAsked === null ? state : { ...state, deleteAsked: null }
}
