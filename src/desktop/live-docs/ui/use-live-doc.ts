import { useMemo, useReducer, useRef, useState } from "react"
import type { AbsoluteRange } from "../adapters/yjs/relative-anchors"
import type { EncodedRelposAnchor, RelposMirror } from "../adapters/yjs/relpos-mirror"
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

export type { EncodedRelposAnchor }

export interface LiveDocView {
  readonly session: DocSession
  readonly shown: LiveShown
  readonly saveVersion: () => Promise<SavedVersion>
  readonly encodeAnchor: (span: AbsoluteRange) => EncodedRelposAnchor | undefined
  readonly resolveAnchor: (anchor: {
    readonly startRelpos?: string
    readonly endRelpos?: string
  }) => AbsoluteRange | undefined
  readonly anchorRevision?: number
}

interface Watched {
  readonly session: DocSession
  readonly saveVersion: () => Promise<SavedVersion>
  readonly encodeAnchor: LiveDocView["encodeAnchor"]
  readonly resolveAnchor: LiveDocView["resolveAnchor"]
}

export interface OldWay {
  readonly waits: boolean
  readonly editing: boolean
}

let loadedMirror: (() => RelposMirror) | undefined

function loadMirrorFactory(): Promise<() => RelposMirror> {
  if (loadedMirror) return Promise.resolve(loadedMirror)
  return import("../adapters/yjs/relpos-mirror").then(({ createRelposMirror }) => {
    loadedMirror = createRelposMirror
    return createRelposMirror
  })
}

function watched(
  session: DocSession,
  tell: (event: LiveShownEvent) => void,
  onMirrorReady: () => void,
): Watched {
  let connection: DocConnection | undefined
  let mirror: RelposMirror | undefined
  let closed = false
  let pending: { readonly update: Uint8Array; readonly fresh: boolean }[] = []

  const record = (update: Uint8Array, fresh: boolean) => {
    if (mirror) {
      mirror.apply(update, fresh)
      return
    }
    if (fresh) pending = [{ update, fresh: true }]
    else pending.push({ update, fresh: false })
  }

  const ensureMirror = () => {
    if (mirror || closed) return
    if (loadedMirror) {
      mirror = loadedMirror()
      for (const entry of pending) mirror.apply(entry.update, entry.fresh)
      pending = []
      return
    }
    void loadMirrorFactory().then((create) => {
      if (closed || mirror) return
      mirror = create()
      for (const entry of pending) mirror.apply(entry.update, entry.fresh)
      pending = []
      onMirrorReady()
    })
  }

  const open: DocSession["open"] = (listener) => {
    closed = false
    ensureMirror()
    const inner = session.open({
      have: () => listener.have(),
      changed: (update) => {
        record(update, false)
        listener.changed(update)
      },
      people: (people) => listener.people(people),
      joined: (joined) => {
        record(joined.update, joined.startOver)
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
    connection = {
      change: (update) => {
        record(update, false)
        inner.change(update)
      },
      presence: (at) => inner.presence(at),
      saveVersion: () => inner.saveVersion(),
      leave: () => {
        closed = true
        pending = []
        mirror?.destroy()
        mirror = undefined
        inner.leave()
      },
    }
    return connection
  }
  return {
    session: { open },
    saveVersion: async () => connection?.saveVersion() ?? { refused: "away" },
    encodeAnchor: (span) => mirror?.encode(span),
    resolveAnchor: (anchor) => mirror?.resolve(anchor),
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
  const [mirrorVersion, bumpMirror] = useReducer((count: number) => count + 1, 0)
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
      bumpMirror,
    )
    return made
  }, [docs, gatewayId, artifactId])
  const session = opened?.session
  const before = held.of === session ? held.shown : liveOpening
  const shown = liveShown(before, { type: "draft", waits, editing })
  if (session !== undefined && shown !== before) setHeld({ of: session, shown })
  return useMemo(
    () => (opened ? { ...opened, shown, anchorRevision: mirrorVersion } : undefined),
    [opened, shown, mirrorVersion],
  )
}
