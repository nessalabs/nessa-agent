import {
  failureReason,
  failureStages,
  type WorkspaceUpdate,
} from "../../application/ports"
import {
  consistentIndex,
  contradicts,
  type SessionSummary,
} from "../../model/workspace-index"
import { fromSource } from "../../model/revision"
import { subscribeAgents } from "../../../../onboarding/model/onboarding"
import { followHandovers, type WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

const {
  catalogListed,
  runtimesListed,
  indexFailed,
  indexLoaded,
  indexRequested,
  sessionRemoved,
  updateReceived,
  updatesReceived,
} = workspaceActions

export function loadWorkspace(): WorkspaceCommand<Promise<void>> {
  return async (dispatch, _getState, { workspace, newId }) => {
    const read = newId()
    dispatch(indexRequested({ read }))
    try {
      const index = await workspace.index()
      const unusable = index.sessions.filter((session) => !fromSource(session))
      if (unusable.length > 0)
        console.warn(
          "The index listed sessions at a revision the source could not have sent",
          unusable.map((session) => session.id),
        )
      const { contradictions } = consistentIndex(index)
      if (contradicts(contradictions))
        console.warn("The index contradicted itself; left out, by id:", contradictions)
      dispatch(indexLoaded({ index, draftId: newId(), read }))
    } catch (error) {
      dispatch(
        indexFailed({
          reason: failureReason(error),
          stages: failureStages(error),
          read,
        }),
      )
    }
  }
}

type SessionUpdate = Exclude<
  WorkspaceUpdate,
  { kind: "resync" | "catalog" | "runtimes" | "chat-places" | "sessions" }
>

function sessionOfUpdate(update: SessionUpdate): string {
  switch (update.kind) {
    case "session":
      return update.session.id
    case "session-removed":
      return update.sessionId
    case "transcript":
      return update.transcript.sessionId
  }
}

function revisionOf(update: SessionUpdate): number {
  switch (update.kind) {
    case "session":
      return update.session.revision
    case "session-removed":
      return update.revision
    case "transcript":
      return update.transcript.revision
  }
}

export function followWorkspace(): WorkspaceCommand<() => void> {
  return (dispatch, _getState, { workspace, newId }) => {
    const stopDescriptions = subscribeAgents(() =>
      dispatch(workspaceActions.agentsDescribed()),
    )
    const stopUpdates = workspace.subscribe((update) => {
      if (update.kind === "resync") {
        void dispatch(loadWorkspace())
        return
      }
      if (update.kind === "chat-places") {
        dispatch(workspaceActions.chatPlacesHeard(update))
        return
      }
      if (update.kind === "catalog") {
        dispatch(catalogListed({ gatewayId: update.gatewayId, catalog: update.catalog }))
        return
      }
      if (update.kind === "runtimes") {
        dispatch(
          runtimesListed({ gatewayId: update.gatewayId, runtimes: update.runtimes }),
        )
        return
      }
      if (update.kind === "sessions") {
        const valid: SessionSummary[] = []
        for (const session of update.sessions) {
          if (!fromSource(session)) {
            console.warn("The workspace source sent an update it could not have sent", {
              kind: "session",
              sessionId: session.id,
              revision: session.revision,
            })
            continue
          }
          valid.push(session)
        }
        if (valid.length > 0) dispatch(updatesReceived({ sessions: valid }))
        return
      }
      if (!fromSource({ revision: revisionOf(update) })) {
        console.warn("The workspace source sent an update it could not have sent", {
          kind: update.kind,
          sessionId: sessionOfUpdate(update),
          revision: revisionOf(update),
        })
        return
      }
      dispatch(
        update.kind === "session-removed"
          ? sessionRemoved({
              sessionId: update.sessionId,
              revision: update.revision,
              draftId: newId(),
            })
          : updateReceived({ update }),
      )
    })
    const stopHandovers = dispatch(followHandovers())
    return () => {
      stopHandovers()
      stopDescriptions()
      stopUpdates()
    }
  }
}
