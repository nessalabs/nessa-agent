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

export function useNextModel(sessionId: string): ModelRef | undefined {
  const live = useWorkspaceSelector((state) => selectNextModel(state, sessionId))
  return useRememberedValue(sessionId, live)
}

export function useSessionModels(sessionId: string) {
  return useWorkspaceSelector((state) => selectSessionModels(state, sessionId))
}
