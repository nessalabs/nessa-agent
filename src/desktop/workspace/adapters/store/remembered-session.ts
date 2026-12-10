/**
 * What a pane was showing, kept for the frames its box stays after the
 * source removes it. The layout drops the pane immediately and the grid
 * holds the box; the record is already gone, so the box would paint empty.
 * The snapshot stays with the component that read it. A later mount of the
 * same id reads the store, and finds nothing once the box has gone.
 *
 * A new session's draft goes the same way. `withPanes` lets it go in the
 * close, and the home would go with it while the box is still there. An
 * established session the source removes does too: `forgetSession` drops
 * its unsent reply, its outbox, a transcript read that failed, the
 * transcript a turn was still running in, a model change still
 * settling, and an approval answer still on its way or refused. The
 * composer, the message still on its way, that failure, Stop, the model
 * notice, and that answer would clear while the box stays. What the
 * composer was showing, that message, the failure, whether the agent was
 * at work, that model change, and that answer stay with the component.
 */
import { useRef } from "react"
import type { Transcript } from "../../model/transcript"
import type { ModelRef, SessionSummary } from "../../model/workspace-index"
import {
  homeShown,
  lastRecord,
  rememberedSession,
  type LastRecord,
} from "../../model/last-record"
import { useWorkspaceSelector } from "./hooks"
import {
  selectDraft,
  selectNextModel,
  selectSession,
  selectSessionModels,
  selectTranscript,
} from "./selectors"

function useLastRecord(sessionId: string) {
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const draft = useWorkspaceSelector(
    (state) => selectDraft(state, sessionId) !== undefined,
  )
  const record = useRef<LastRecord<SessionSummary> | null>(null)
  record.current = lastRecord(record.current, sessionId, { session, draft })
  return { record: record.current, draft }
}

export function useRememberedSession(sessionId: string): SessionSummary | undefined {
  return rememberedSession(useLastRecord(sessionId).record, sessionId)
}

export function useRememberedTranscript(sessionId: string): Transcript | undefined {
  const live = useWorkspaceSelector((state) => selectTranscript(state, sessionId))
  const remembered = useRef<{ id: string; transcript: Transcript } | null>(null)
  if (live) remembered.current = { id: sessionId, transcript: live }
  return (
    live ??
    (remembered.current?.id === sessionId ? remembered.current.transcript : undefined)
  )
}

/**
 * What a pane shows of `sessionId`: the session it lists, or a new session's
 * home. The live draft shows the home. So does a draft the close already let
 * go, while its box stays and nothing newer took the id: the layout drops the
 * record at once. A session this pane started is listed, so the home goes
 * with the record.
 */
export function usePaneRecord(
  sessionId: string,
  liveSession: string,
): { session: SessionSummary | undefined; home: boolean } {
  const { record, draft } = useLastRecord(sessionId)
  return {
    session: rememberedSession(record, sessionId),
    home: homeShown(record, sessionId, { draft, paneSession: liveSession }),
  }
}

/**
 * The value last read while `sessionId` was a draft or a listed session,
 * for the frames after that record is gone and the box is still on screen.
 * A session this component has not shown keeps the live value.
 */
export function useRememberedValue<T>(sessionId: string, live: T): T {
  const present = useWorkspaceSelector(
    (state) =>
      selectDraft(state, sessionId) !== undefined ||
      selectSession(state, sessionId) !== undefined,
  )
  const remembered = useRef<{ id: string; value: T } | null>(null)
  if (present) remembered.current = { id: sessionId, value: live }
  if (present || remembered.current?.id !== sessionId) return live
  return remembered.current.value
}

/**
 * The model a session's next message is sent with (`modelForNextTurn`),
 * selected, so a choice made anywhere — the picker, an agent's `chooseModel`,
 * a newer summary from the source — is what the composer and the setup card
 * follow while they stay mounted.
 */
export function useNextModel(sessionId: string): ModelRef | undefined {
  const live = useWorkspaceSelector((state) => selectNextModel(state, sessionId))
  return useRememberedValue(sessionId, live)
}

export function useSessionModels(sessionId: string) {
  return useWorkspaceSelector((state) => selectSessionModels(state, sessionId))
}
