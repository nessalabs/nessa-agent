import { useMemo, useRef, useState } from "react"
import type { DocSession, LiveDocKey, LiveDocs } from "../application/ports"
import type { NotSaved } from "../model/doc"
import {
  liveOpening,
  liveShown,
  type LiveShown,
  type LiveShownEvent,
} from "../model/shown"

export interface LiveDocView {
  readonly session: DocSession
  readonly shown: LiveShown
}

export interface OldWay {
  readonly waits: boolean
  readonly editing: boolean
}

function watched(session: DocSession, tell: (event: LiveShownEvent) => void): DocSession {
  return {
    open: (listener) =>
      session.open({
        have: () => listener.have(),
        changed: (update) => listener.changed(update),
        people: (people) => listener.people(people),
        joined: (joined) => {
          listener.joined(joined)
          tell({ type: "joined", canWrite: joined.canWrite })
        },
        access: (canWrite) => {
          listener.access(canWrite)
          tell({ type: "access", canWrite })
        },
        status: (status) => {
          listener.status(status)
          tell({ type: "status", status })
        },
        ended: (reason) => {
          listener.ended(reason)
          tell({ type: "ended", reason })
        },
      }),
  }
}

export function useLiveDoc(
  docs: LiveDocs | undefined,
  { gatewayId, artifactId }: LiveDocKey,
  { waits, editing }: OldWay,
  notSaved: (reason: NotSaved) => void,
): LiveDocView | undefined {
  const told = useRef(notSaved)
  told.current = notSaved
  const [held, setHeld] = useState<{ of?: DocSession; shown: LiveShown }>({
    shown: liveOpening,
  })
  const session = useMemo(() => {
    if (docs === undefined) return undefined
    const tell = (event: LiveShownEvent) =>
      setHeld(({ of, shown }) => ({
        of: made,
        shown: liveShown(of === made ? shown : liveOpening, event),
      }))
    const made: DocSession = watched(
      docs.session(
        { gatewayId, artifactId },
        {
          notSaved: (reason) => told.current(reason),
          notLive: () => tell({ type: "not_live" }),
        },
      ),
      tell,
    )
    return made
  }, [docs, gatewayId, artifactId])
  const before = held.of === session ? held.shown : liveOpening
  const shown = liveShown(before, { type: "draft", waits, editing })
  if (session !== undefined && shown !== before) setHeld({ of: session, shown })
  return useMemo(() => session && { session, shown }, [session, shown])
}
