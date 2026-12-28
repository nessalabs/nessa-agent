import {
  draftRestarted,
  draftSettled,
  emptyDraft,
  type ShareDraft,
  type ShareGrant,
  type SharingChoices,
  type SharingFailure,
} from "../../model/sharing"
import type {
  ShareChange,
  ShareConfirming,
  ShareDialog,
  ShareReadFailure,
  WorkspaceState,
} from "../workspace-state"

export type ReadAnswer<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly reason: SharingFailure }

export type ChangeSettled =
  | { readonly outcome: "done"; readonly held: number | null }
  | { readonly outcome: SharingFailure }

export function shareOpened(
  state: WorkspaceState,
  { sessionId, opening, read }: { sessionId: string; opening: string; read: string },
): WorkspaceState {
  return {
    ...state,
    share: {
      sessionId,
      opening,
      grants: null,
      choices: null,
      reading: read,
      readFailure: null,
      settled: null,
      confirming: null,
      draft: emptyDraft(null),
    },
  }
}

export function shareClosed(state: WorkspaceState): WorkspaceState {
  return state.share === null ? state : { ...state, share: null }
}

function current(state: WorkspaceState, opening: string): ShareDialog | null {
  return state.share?.opening === opening ? state.share : null
}

function withDialog(state: WorkspaceState, dialog: ShareDialog): WorkspaceState {
  return { ...state, share: dialog }
}

export function sharesReading(
  state: WorkspaceState,
  { opening, read }: { opening: string; read: string },
): WorkspaceState {
  const dialog = current(state, opening)
  return dialog ? withDialog(state, { ...dialog, reading: read }) : state
}

export function sharesRead(
  state: WorkspaceState,
  {
    opening,
    read,
    grants,
    choices,
  }: {
    opening: string
    read: string
    grants: ReadAnswer<readonly ShareGrant[]>
    choices: ReadAnswer<SharingChoices>
  },
): WorkspaceState {
  const dialog = current(state, opening)
  if (!dialog || dialog.reading !== read) return state
  const readFailure: ShareReadFailure | null = !grants.ok
    ? { part: "grants", reason: grants.reason }
    : !choices.ok
      ? { part: "choices", reason: choices.reason }
      : null
  return withDialog(state, {
    ...dialog,
    grants: grants.ok ? grants.value : dialog.grants,
    choices: choices.ok ? choices.value : dialog.choices,
    reading: null,
    readFailure,
    settled:
      grants.ok && dialog.settled ? { ...dialog.settled, listed: true } : dialog.settled,
    confirming: grants.ok
      ? stillListed(dialog.confirming, grants.value)
      : dialog.confirming,
  })
}

function stillListed(
  confirming: ShareConfirming | null,
  grants: readonly ShareGrant[],
): ShareConfirming | null {
  if (confirming === null) return null
  const listed = grants.find((grant) => grant.credentialId === confirming.credentialId)
  return listed?.policyRevision === confirming.policyRevision ? confirming : null
}

export function formHeld(state: WorkspaceState): boolean {
  const dialog = state.share
  return (
    state.shareChange !== null ||
    (dialog !== null &&
      (dialog.reading !== null || (dialog.settled !== null && !dialog.settled.listed)))
  )
}

export function waitingOn(
  state: WorkspaceState,
): "this-session" | "another-session" | null {
  const change = state.shareChange
  if (change === null || state.share === null) return null
  return change.sessionId === state.share.sessionId ? "this-session" : "another-session"
}

export function shareDrafted(
  state: WorkspaceState,
  { opening, draft }: { opening: string; draft: ShareDraft },
): WorkspaceState {
  const dialog = current(state, opening)
  return dialog && !formHeld(state) ? withDialog(state, { ...dialog, draft }) : state
}

export function shareRestarted(
  state: WorkspaceState,
  { opening }: { opening: string },
): WorkspaceState {
  const dialog = current(state, opening)
  if (!dialog?.grants) return state
  return shareDrafted(state, {
    opening,
    draft: draftRestarted(dialog.draft, dialog.grants),
  })
}

export function canChange(state: WorkspaceState, opening: string): boolean {
  const dialog = current(state, opening)
  return dialog !== null && !formHeld(state) && dialog.grants !== null
}

export function shareConfirming(
  state: WorkspaceState,
  { opening, credentialId }: { opening: string; credentialId: string },
): WorkspaceState {
  const dialog = current(state, opening)
  const grant = dialog?.grants?.find((each) => each.credentialId === credentialId)
  if (!dialog || !grant || !canChange(state, opening)) return state
  return withDialog(state, {
    ...dialog,
    confirming: { credentialId, policyRevision: grant.policyRevision },
  })
}

export function shareConfirmCancelled(
  state: WorkspaceState,
  { opening }: { opening: string },
): WorkspaceState {
  const dialog = current(state, opening)
  return dialog?.confirming ? withDialog(state, { ...dialog, confirming: null }) : state
}

export function shareChanging(
  state: WorkspaceState,
  { opening, change }: { opening: string; change: ShareChange },
): WorkspaceState {
  const dialog = current(state, opening)
  if (!dialog || !canChange(state, opening)) return state
  return {
    ...state,
    shareChange: { sessionId: dialog.sessionId, change },
    share: { ...dialog, settled: null, confirming: null },
  }
}

function deviceOf(change: ShareChange): string {
  return change.kind === "share" ? change.request.credentialId : change.credentialId
}

export function shareChanged(
  state: WorkspaceState,
  { settled, read }: { settled: ChangeSettled; read: string },
): WorkspaceState {
  const change = state.shareChange
  if (change === null) return state
  const next = { ...state, shareChange: null }
  const dialog = state.share
  if (dialog?.sessionId !== change.sessionId) return next
  return withDialog(next, {
    ...dialog,
    settled: { change: change.change, outcome: settled.outcome, listed: false },
    reading: read,
    draft:
      settled.outcome === "done"
        ? draftSettled(dialog.draft, deviceOf(change.change), settled.held)
        : dialog.draft,
  })
}
