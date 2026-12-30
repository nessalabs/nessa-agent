import { sendWaitingMessage } from "./commands"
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
  isReadWhereItRuns,
  sessionOf,
  type WorkspaceState,
  type ReturnedDraft,
} from "../../application/workspace-state"
import { fromSource, knownToSource } from "../../model/revision"
import { workspaceActions } from "./slice"
import { shownWindow } from "../../application/usecases/window"
import {
  draftsToAskFor,
  draftsToName,
  keptDraftsMayHaveChanged,
  keptDraftsOf,
} from "../../application/usecases/kept-drafts"
import {
  imageNamesMayHaveChanged,
  keptImageUrls,
  namedImageUrls,
  releasedImageUrls,
} from "../../application/usecases/draft-images"

type Root = { workspace: WorkspaceState }
type Dispatch = ThunkDispatch<Root, WorkspaceDependencies, UnknownAction>

export function workspaceEffects(
  dependencies: WorkspaceDependencies,
): ListenerMiddlewareInstance<Root, Dispatch> {
  const listener = createListenerMiddleware<Root, Dispatch>()
  const reading = new Map<string, { readonly token: symbol; readonly asked: number }>()
  let asked = 0
  const indexAsked = new Map<string, number>()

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
    Promise.resolve()
      .then(() => dependencies.workspace.transcript(sessionId))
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
      current.workspace.sideChats !== previous.workspace.sideChats ||
      current.workspace.content !== previous.workspace.content ||
      current.workspace.overview !== previous.workspace.overview ||
      current.workspace.view !== previous.workspace.view ||
      current.workspace.chrome !== previous.workspace.chrome ||
      current.workspace.arrangement !== previous.workspace.arrangement ||
      current.workspace.heldSession !== previous.workspace.heldSession ||
      current.workspace.chatDetails.view !== previous.workspace.chatDetails.view ||
      current.workspace.transcriptFailures !== previous.workspace.transcriptFailures,
    effect: (_action, api) => {
      const state = api.getState().workspace
      for (const sessionId of [...reading.keys()])
        if (!sessionOf(state, sessionId)) reading.delete(sessionId)
      for (const sessionId of shownSessionIds(state)) {
        if (
          isReadWhereItRuns(state, sessionId) ||
          entry(state.transcriptFailures, sessionId)
        )
          continue
        read(sessionId, api.dispatch)
      }
    },
  })

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      heldToFollow(current.workspace) !== heldToFollow(previous.workspace),
    effect: (_action, api) => {
      dependencies.workspace.keepFollowing(heldToFollow(api.getState().workspace))
    },
  })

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

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.overview.filter !== previous.workspace.overview.filter,
    effect: (_action, api) => {
      dependencies.overviewFilter.write(api.getState().workspace.overview.filter)
    },
  })

  listener.startListening({
    predicate: (_action: UnknownAction, current, previous) =>
      current.workspace.panes !== previous.workspace.panes ||
      current.workspace.sessions !== previous.workspace.sessions,
    effect: (_action, api) => {
      for (const sessionId of unreadShown(api.getState().workspace)) {
        if (!sessionOf(api.getState().workspace, sessionId)?.unread) continue
        api.dispatch(workspaceActions.sessionRead({ sessionId }))
        Promise.resolve()
          .then(() => dependencies.workspace.markRead(sessionId))
          .catch((error: unknown) => {
            console.warn("Could not mark a session read", sessionId, failureReason(error))
          })
      }
    },
  })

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
  listener.startListening({
    predicate: (_action, current, previous) =>
      keptDraftsMayHaveChanged(previous.workspace, current.workspace),
    effect: (_action, api) => {
      const { unnamed, emptied } = draftsToName(api.getState().workspace)
      if (unnamed.length > 0 || emptied.length > 0)
        api.dispatch(
          workspaceActions.draftsNamed({
            ids: Object.fromEntries(unnamed.map((id) => [id, dependencies.newId()])),
          }),
        )
      dependencies.draftKeeper?.keep()
    },
  })

  let isReadingDrafts = false
  listener.startListening({
    actionCreator: workspaceActions.indexRequested,
    effect: (_action, api) => {
      const keeper = dependencies.draftKeeper
      if (!keeper || isReadingDrafts) return
      isReadingDrafts = true
      const state = () => api.getState().workspace
      keeper.open({
        held: () => keptDraftsOf(state()),
        returned: (drafts) => {
          api.dispatch(workspaceActions.keptDraftsReturned({ drafts }))
          const named = namedImageUrls(state())
          for (const url of keptImageUrls(drafts))
            if (url && !named.has(url)) URL.revokeObjectURL(url)
        },
        rehomed: (change) => void api.dispatch(workspaceActions.draftsRehomed(change)),
      })
    },
  })

  const fatesAsked = new WeakSet<ReturnedDraft>()
  const unanswered = new WeakSet<ReturnedDraft>()
  listener.startListening({
    predicate: (action, current, previous) =>
      workspaceActions.indexLoaded.match(action) ||
      current.workspace.returnedDrafts !== previous.workspace.returnedDrafts,
    effect: (action, api) => {
      const returnedNow = (sessionId: string) =>
        entry(api.getState().workspace.returnedDrafts, sessionId)
      const asksAgain = workspaceActions.indexLoaded.match(action)
      for (const sessionId of draftsToAskFor(api.getState().workspace)) {
        const returned = returnedNow(sessionId)
        if (
          !returned ||
          (fatesAsked.has(returned) && !(asksAgain && unanswered.has(returned)))
        )
          continue
        fatesAsked.add(returned)
        unanswered.delete(returned)
        Promise.resolve()
          .then(() => dependencies.workspace.chatFate?.(sessionId))
          .then(
            (fate) => {
              if (fate && returnedNow(sessionId) === returned)
                api.dispatch(workspaceActions.draftFateLearned({ sessionId, fate }))
            },
            (error: unknown) => {
              unanswered.add(returned)
              console.warn(
                "Could not learn whether a kept draft's chat is still there",
                sessionId,
                failureReason(error),
              )
            },
          )
      }
    },
  })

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

function heldToFollow(state: WorkspaceState): string | null {
  const held = state.heldSession
  if (held === null) return null
  const session = sessionOf(state, held)
  return session !== undefined && knownToSource(session) ? held : null
}
