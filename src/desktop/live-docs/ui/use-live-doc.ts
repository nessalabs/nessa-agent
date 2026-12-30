import { useMemo, useRef, useState } from "react"
import type {
  DocConnection,
  DocSession,
  LiveDocKey,
  LiveDocs,
  Lost,
  SavedVersion,
} from "../application/ports"
import {
  liveOpening,
  liveShown,
  type LiveShown,
  type LiveShownEvent,
} from "../model/shown"

export interface LiveDocView {
  readonly session: DocSession
  readonly shown: LiveShown
  readonly saveVersion: () => Promise<SavedVersion>
}

interface Watched {
  readonly session: DocSession
  readonly saveVersion: () => Promise<SavedVersion>
}

export interface OldWay {
  readonly waits: boolean
  readonly editing: boolean
}

function watched(session: DocSession, tell: (event: LiveShownEvent) => void): Watched {
  let connection: DocConnection | undefined
  const open: DocSession["open"] = (listener) => {
    connection = session.open({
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
    })
    return connection
  }
  return {
    session: { open },
    saveVersion: async () => connection?.saveVersion() ?? { refused: "away" },
  }
}

export function useLiveDoc(
  docs: LiveDocs | undefined,
  { gatewayId, artifactId }: LiveDocKey,
  { waits, editing }: OldWay,
  notSaved: (lost: Lost) => Promise<void>,
): LiveDocView | undefined {
  const told = useRef(notSaved)
  told.current = notSaved
  const [held, setHeld] = useState<{ of?: DocSession; shown: LiveShown }>({
    shown: liveOpening,
  })
  const opened = useMemo(() => {
    if (docs === undefined) return undefined
    const tell = (event: LiveShownEvent) =>
      setHeld(({ of, shown }) => ({
        of: made.session,
        shown: liveShown(of === made.session ? shown : liveOpening, event),
      }))
    const made: Watched = watched(
      docs.session(
        { gatewayId, artifactId },
        {
          notSaved: (lost) => told.current(lost),
          notLive: () => tell({ type: "not_live" }),
        },
      ),
      tell,
    )
    return made
  }, [docs, gatewayId, artifactId])
  const session = opened?.session
  const before = held.of === session ? held.shown : liveOpening
  const shown = liveShown(before, { type: "draft", waits, editing })
  if (session !== undefined && shown !== before) setHeld({ of: session, shown })
  return useMemo(() => opened && { ...opened, shown }, [opened, shown])
}
