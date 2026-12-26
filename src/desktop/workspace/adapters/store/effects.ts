import { sendWaitingMessage } from "./commands"
/**
 * What follows from a change of state, whoever caused it — a click, a
 * keystroke, an agent's dispatch: a session on screen now — in a pane, in
 * the open Agents overview, or asked about by the session list
 * (`shownSessionIds`) — has its conversation read,
 * once (a refused read waits for `retryTranscript`); the index read again —
 * the resync — reads every conversation on screen again, setting aside any
 * read already on its way, which may predate what the stream lost; a
 * session shown in a pane is marked read, here and at the source; the open
 * overview keeps a session chosen; and its filter is remembered.
 * Commands stay plain actions because these run beside the reducer rather
 * than inside each command.
 */
import {
  createListenerMiddleware,
  type ListenerMiddlewareInstance,
  type ThunkDispatch,
  type UnknownAction,
} from "@reduxjs/toolkit"
import { failureReason, type WorkspaceDependencies } from "../../application/ports"
import { shownSessionIds, unreadShown } from "../../application/usecases/updates"
import { pendingAccess } from "../../application/usecases/access"
import { applyPendingAccess } from "./access-commands"
import {
  entry,
  isHeldSomewhere,
  sessionOf,
  type WorkspaceState,
} from "../../application/workspace-state"
import { fromSource, knownToSource } from "../../model/revision"
import { workspaceActions } from "./slice"
import { shownWindow } from "../../application/usecases/window"
import {
  imageNamesMayHaveChanged,
  releasedImageUrls,
} from "../../application/usecases/draft-images"

type Root = { workspace: WorkspaceState }
/** The store's own dispatch: thunks run with the window's dependencies (`store.ts`). */
type Dispatch = ThunkDispatch<Root, WorkspaceDependencies, UnknownAction>

export function workspaceEffects(
  dependencies: WorkspaceDependencies,
): ListenerMiddlewareInstance<Root, Dispatch> {
  const listener = createListenerMiddleware<Root, Dispatch>()
  // Reads in flight, so a session is asked for once however often panes
  // change. Each has its own token: a session let go while it was read — no
  // longer listed — forgets its read, and the answer, whenever it comes, is
  // let go with it; listed again and shown, it is read afresh. Each is
  // numbered in the order asked, so a resync can tell a read asked before
  // the index was (which may predate what the stream lost) from one after.
  const reading = new Map<string, { readonly token: symbol; readonly asked: number }>()
  let asked = 0
  // For each read of the index on its way, by its name: the last read asked before it.
  const indexAsked = new Map<string, number>()

  /**
   * Reads a shown session's conversation, unless a read of it is on its way
   * already — asked after `since`, when given: an earlier one is set aside,
   * and its answer let go.
   */
  const read = (
    sessionId: string,
    dispatch: (action: UnknownAction) => unknown,
    since = -Infinity,
  ) => {
    const inFlight = reading.get(sessionId)
    if (inFlight && inFlight.asked > since) return
    const token = Symbol(sessionId)
    reading.set(sessionId, { token, asked: ++asked })
    const answered = (answer: () => void) => {
      if (reading.get(sessionId)?.token !== token) return
      reading.delete(sessionId)
      answer()
    }
    // Asked in a promise, so an adapter that throws still answers.
    Promise.resolve()
      .then(() => dependencies.workspace.transcript(sessionId))
      // An answer the window cannot use — another session's, or at a revision
      // the source could not have sent — is a fault, and the pane says so.
      .then((transcript) => {
        if (transcript.sessionId !== sessionId || !fromSource(transcript))
          throw new Error(
            `The source answered a read of ${sessionId} it could not have sent`,
          )
        return transcript
      })
      .then(
        (transcript) =>
          answered(() => dispatch(workspaceActions.transcriptLoaded({ transcript }))),
        (error: unknown) =>
          answered(() =>
            dispatch(
              workspaceActions.transcriptFailed({
                sessionId,
                reason: failureReason(error),
              }),
            ),
          ),
      )
  }

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.panes !== previous.workspace.panes ||
      current.workspace.sessions !== previous.workspace.sessions ||
      current.workspace.content !== previous.workspace.content ||
      current.workspace.overview !== previous.workspace.overview ||
      // The session list's requests: what it lists, and whether it is drawn.
      current.workspace.view !== previous.workspace.view ||
      current.workspace.chrome !== previous.workspace.chrome ||
      current.workspace.arrangement !== previous.workspace.arrangement ||
      // A session held off screen is read as a shown one is.
      current.workspace.heldSession !== previous.workspace.heldSession ||
      current.workspace.chatDetails.view !== previous.workspace.chatDetails.view ||
      current.workspace.transcriptFailures !== previous.workspace.transcriptFailures,
    effect: (_action, api) => {
      const state = api.getState().workspace
      for (const sessionId of [...reading.keys()])
        if (!isHeldSomewhere(state, sessionId)) reading.delete(sessionId)
      for (const sessionId of shownSessionIds(state)) {
        // Held, being read, or refused: a refused read waits to be asked for again.
        if (
          entry(state.transcripts, sessionId) ||
          entry(state.transcriptFailures, sessionId)
        )
          continue
        read(sessionId, api.dispatch)
      }
    },
  })

  // The session held off screen is the source's to keep following, once the
  // source knows it: as with a shown session (`shownSessionIds`), a draft or
  // a session whose first message is still on its way is not there to
  // follow, and asking would have the source take it out as gone. It is
  // told again as soon as the source knows it.
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      heldToFollow(current.workspace) !== heldToFollow(previous.workspace),
    effect: (_action, api) => {
      dependencies.workspace.keepFollowing(heldToFollow(api.getState().workspace))
    },
  })

  // What the window shows is told whenever it changes, whoever changed it,
  // for the person's agents to read. Built from state each time, so the same
  // window is said once however many actions arrive before it changes. The
  // gateway holds no window until one is said, so no panes is said only after some.
  let told = JSON.stringify(null)
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.panes !== previous.workspace.panes ||
      current.workspace.arrangement !== previous.workspace.arrangement ||
      current.workspace.chrome !== previous.workspace.chrome ||
      current.workspace.content !== previous.workspace.content ||
      current.workspace.sessions !== previous.workspace.sessions ||
      current.workspace.drafts !== previous.workspace.drafts ||
      current.workspace.panels !== previous.workspace.panels ||
      current.workspace.panelOpen !== previous.workspace.panelOpen,
    effect: (_action, api) => {
      const publisher = dependencies.windowPublisher
      if (!publisher) return
      const window = shownWindow(api.getState().workspace)
      const said = JSON.stringify(window)
      if (said === told) return
      told = said
      publisher.publish(window)
    },
  })

  // The index read again is the resync for what the stream lost: every
  // conversation on screen is read again, held or not, and a read already on
  // its way is set aside unless it was asked after the index was — one asked
  // before may predate the loss. The newer of the read's answer and what is
  // held is kept; the same revision is kept too when its content was let go
  // (`transcriptLoaded`).
  listener.startListening({
    actionCreator: workspaceActions.indexRequested,
    effect: ({ payload }) => {
      indexAsked.set(payload.read, asked)
    },
  })
  listener.startListening({
    actionCreator: workspaceActions.indexFailed,
    effect: ({ payload }) => {
      indexAsked.delete(payload.read)
    },
  })
  listener.startListening({
    actionCreator: workspaceActions.indexLoaded,
    effect: ({ payload }, api) => {
      const since = indexAsked.get(payload.read) ?? asked
      indexAsked.delete(payload.read)
      for (const sessionId of shownSessionIds(api.getState().workspace))
        read(sessionId, api.dispatch, since)
    },
  })

  listener.startListening({
    actionCreator: workspaceActions.outputsRefreshed,
    effect: ({ payload }, api) => {
      if (sessionOf(api.getState().workspace, payload.sessionId))
        read(payload.sessionId, api.dispatch, asked)
    },
  })

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.outputPins.length > 0 &&
      (current.workspace.transcripts !== previous.workspace.transcripts ||
        current.workspace.removed !== previous.workspace.removed),
    effect: (_action, api) => {
      api.dispatch(workspaceActions.outputPinsKept())
    },
  })

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.outputPins !== previous.workspace.outputPins,
    effect: (_action, api) => {
      dependencies.outputPins?.write(api.getState().workspace.outputPins)
    },
  })

  // The open overview always has an item chosen while it lists one: on
  // opening, and once the chosen one is gone (`keepOverviewChoice`).
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.content === "agents" &&
      (current.workspace.content !== previous.workspace.content ||
        current.workspace.overview !== previous.workspace.overview ||
        current.workspace.sessions !== previous.workspace.sessions ||
        current.workspace.terminals !== previous.workspace.terminals),
    effect: (_action, api) => {
      api.dispatch(workspaceActions.overviewChoiceKept({ now: dependencies.now() }))
    },
  })

  // The overview's filter is the store's; it is only kept outside, between launches.
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.overview.filter !== previous.workspace.overview.filter,
    effect: (_action, api) => {
      dependencies.overviewFilter.write(api.getState().workspace.overview.filter)
    },
  })

  // Showing a session is reading it — the first one the workspace opens on,
  // one an agent opens, one marked unread again while shown. This is the one
  // place that says so, here and to the source.
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.panes !== previous.workspace.panes ||
      current.workspace.sessions !== previous.workspace.sessions,
    effect: (_action, api) => {
      for (const sessionId of unreadShown(api.getState().workspace)) {
        // Read already by a run this dispatch started: told once.
        if (!sessionOf(api.getState().workspace, sessionId)?.unread) continue
        api.dispatch(workspaceActions.sessionRead({ sessionId }))
        // Survivable: the mark stays cleared here, and the source says otherwise if it must.
        Promise.resolve()
          .then(() => dependencies.workspace.markRead(sessionId))
          .catch((error: unknown) => {
            console.warn("Could not mark a session read", sessionId, failureReason(error))
          })
      }
    },
  })

  // A pending choice of access is asked of the source when `pendingAccess`
  // says it is due. `askSource` marks it on its way first, so it is asked once.
  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      (current.workspace.accessChoices !== previous.workspace.accessChoices ||
        current.workspace.transcripts !== previous.workspace.transcripts) &&
      pendingAccess(current.workspace).length > 0,
    effect: (_action, api) => {
      for (const ready of pendingAccess(api.getState().workspace))
        void api.dispatch(applyPendingAccess(ready))
    },
  })

  listener.startListening({
    predicate: (_action, current, previous) =>
      current.workspace.transcripts !== previous.workspace.transcripts ||
      current.workspace.sessions !== previous.workspace.sessions ||
      current.workspace.outbox !== previous.workspace.outbox ||
      current.workspace.chatPlaces !== previous.workspace.chatPlaces ||
      current.workspace.chatMoves !== previous.workspace.chatMoves ||
      current.workspace.accessChoices !== previous.workspace.accessChoices ||
      current.workspace.modelChoices !== previous.workspace.modelChoices,
    effect: (_action, api) => {
      const state = api.getState().workspace
      for (const [sessionId, messages] of Object.entries(state.outbox))
        if (messages.some((row) => row.delivery?.state === "waiting"))
          api.dispatch(sendWaitingMessage(sessionId))
    },
  })
  // A pasted image's bytes are held for as long as the workspace names them.
  listener.startListening({
    predicate: (_action, current, previous) =>
      imageNamesMayHaveChanged(previous.workspace, current.workspace),
    effect: (_action, api) => {
      for (const url of releasedImageUrls(
        api.getOriginalState().workspace,
        api.getState().workspace,
      ))
        URL.revokeObjectURL(url)
    },
  })
  return listener
}

/** The held session, while the source knows it; null otherwise. */
function heldToFollow(state: WorkspaceState): string | null {
  const held = state.heldSession
  if (held === null) return null
  const session = sessionOf(state, held)
  return session !== undefined && knownToSource(session) ? held : null
}
