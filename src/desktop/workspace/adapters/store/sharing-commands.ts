import { sharingFailure, type SharingSource } from "../../application/ports"
import {
  canChange,
  type ChangeSettled,
  type ReadAnswer,
} from "../../application/usecases/sharing"
import type { ShareChange } from "../../application/workspace-state"
import { requestFrom, type ShareDraft } from "../../model/sharing"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const {
  shareOpened,
  sharesReading,
  sharesRead,
  shareChanging,
  shareChanged,
  shareDrafted,
  shareRestarted,
  shareConfirming,
  shareConfirmCancelled,
} = workspaceActions

async function answer<T>(call: () => Promise<T>): Promise<ReadAnswer<T>> {
  try {
    return { ok: true, value: await call() }
  } catch (error) {
    return { ok: false, reason: sharingFailure(error) }
  }
}

function readInto(
  sharing: SharingSource,
  opening: string,
  sessionId: string,
  read: string,
): WorkspaceCommand<Promise<void>> {
  return async (dispatch) => {
    const [grants, choices] = await Promise.all([
      answer(() => sharing.grants(sessionId)),
      answer(() => sharing.choices()),
    ])
    dispatch(sharesRead({ opening, read, grants, choices }))
  }
}

export function openShare({
  sessionId,
}: {
  sessionId: string
}): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { sharing, newId }) => {
    if (!sharing) return
    const opening = newId()
    const asked = newId()
    dispatch(shareOpened({ sessionId, opening, read: asked }))
    await dispatch(readInto(sharing, opening, sessionId, asked))
  }
}

export function draftShare({ draft }: { draft: ShareDraft }): WorkspaceCommand<void> {
  return (dispatch, getState) => {
    const dialog = getState().workspace.share
    if (dialog) dispatch(shareDrafted({ opening: dialog.opening, draft }))
  }
}

export function restartShare(): WorkspaceCommand<void> {
  return (dispatch, getState) => {
    const dialog = getState().workspace.share
    if (dialog) dispatch(shareRestarted({ opening: dialog.opening }))
  }
}

export function readShares(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { sharing, newId }) => {
    const dialog = getState().workspace.share
    if (!dialog || !sharing) return
    const asked = newId()
    dispatch(sharesReading({ opening: dialog.opening, read: asked }))
    await dispatch(readInto(sharing, dialog.opening, dialog.sessionId, asked))
  }
}

function change(made: ShareChange): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState, { sharing, newId }) => {
    const dialog = getState().workspace.share
    if (!dialog || !sharing || !canChange(getState().workspace, dialog.opening)) return
    const { sessionId } = dialog
    dispatch(shareChanging({ opening: dialog.opening, change: made }))
    let settled: ChangeSettled
    try {
      if (made.kind === "share")
        settled = {
          outcome: "done",
          held: await sharing.share(sessionId, made.request, newId()),
        }
      else {
        await sharing.unshare(
          sessionId,
          made.credentialId,
          made.expectedPolicyRevision,
          newId(),
        )
        settled = { outcome: "done", held: null }
      }
    } catch (error) {
      settled = { outcome: sharingFailure(error) }
    }
    const asked = newId()
    dispatch(shareChanged({ settled, read: asked }))
    const open = getState().workspace.share
    if (open?.sessionId === sessionId && open.reading === asked)
      await dispatch(readInto(sharing, open.opening, sessionId, asked))
  }
}

export function shareSession(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState) => {
    const dialog = getState().workspace.share
    if (!dialog?.grants || !dialog.choices) return
    const outcome = requestFrom(dialog.draft, dialog.grants, dialog.choices.limits)
    if (outcome.ok) await dispatch(change({ kind: "share", request: outcome.request }))
  }
}

export function askRevoke({
  credentialId,
}: {
  credentialId: string
}): WorkspaceCommand<void> {
  return (dispatch, getState) => {
    const dialog = getState().workspace.share
    if (dialog) dispatch(shareConfirming({ opening: dialog.opening, credentialId }))
  }
}

export function cancelRevoke(): WorkspaceCommand<void> {
  return (dispatch, getState) => {
    const dialog = getState().workspace.share
    if (dialog) dispatch(shareConfirmCancelled({ opening: dialog.opening }))
  }
}

export function revokeShare(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, getState) => {
    const asked = getState().workspace.share?.confirming
    if (!asked) return
    await dispatch(
      change({
        kind: "revoke",
        credentialId: asked.credentialId,
        expectedPolicyRevision: asked.policyRevision,
      }),
    )
  }
}
