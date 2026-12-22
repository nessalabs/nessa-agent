import { useCallback, useEffect, useMemo, useRef } from "react"
import { useCloudSources, useHeld } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CopiesChange, CopyStates } from "../../cloud/model/copies"
import { maySend } from "../../cloud/model/held"
import { copyReads, readLivePages } from "../application/place-reads"
import type { LivePages, PlacesKnown } from "../model/library-where"
import type { LibraryRow } from "../model/library-row"
import { readFailure, useChangeFailure } from "./change-failure"

export interface ArtifactPlaces {
  readonly offered: boolean
  readonly known: PlacesKnown
  readonly failed: boolean
  readonly busy: boolean
  readonly retry: () => void
  readonly sync: (artifact: ArtifactRef, on: boolean) => void
}

const noPages: LivePages = new Map()
const noStates: CopyStates = new Map()
const titleOf = (change: CopiesChange) =>
  change.on ? "Couldn’t sync this artifact" : "Couldn’t stop syncing this artifact"

export function useArtifactPlaces(rows: readonly LibraryRow[]): ArtifactPlaces {
  const { publish, copies } = useCloudSources()
  const refs = useMemo(
    () =>
      rows
        .filter((row) => row.reach !== "share")
        .map(({ gatewayId, artifactId }) => ({ gatewayId, artifactId })),
    [rows],
  )
  const wanted = useRef(refs)
  wanted.current = refs
  const reads = useMemo(
    () => (copies ? copyReads(copies, () => wanted.current) : undefined),
    [copies],
  )
  const pages = useHeld<LivePages>("library-pages", {
    read: () => (publish ? readLivePages(publish) : Promise.resolve(noPages)),
    ...(publish ? { follow: (changed) => publish.follow(changed) } : {}),
  })
  const states = useHeld<CopyStates, CopiesChange>("library-copies", {
    read: () => (reads ? reads.read() : Promise.resolve(noStates)),
    ...(copies && reads
      ? {
          change: async (requestId, change) => {
            try {
              await copies.change(requestId, change)
            } finally {
              reads.forget()
            }
          },
          follow: (changed) =>
            copies.follow(() => {
              reads.forget()
              changed()
            }),
        }
      : {}),
  })
  const { reread, send, dismiss } = states
  const refsKey = refs.map(artifactRefKey).join("\n")
  useEffect(() => {
    if (reads) reread()
  }, [reads, reread, refsKey])
  useChangeFailure("library:sync", states.change, titleOf, dismiss)
  const rereadPages = pages.reread
  const retry = useCallback(() => {
    rereadPages()
    reread()
  }, [rereadPages, reread])
  const sync = useCallback(
    (artifact: ArtifactRef, on: boolean) => void send({ kind: "keep_one", artifact, on }),
    [send],
  )
  const live = pages.read.kind === "read" ? pages.read.value : undefined
  const held = copies && states.read.kind === "read" ? states.read.value : undefined
  const known = useMemo(() => ({ pages: live, copies: held }), [live, held])
  const pagesFailure = readFailure(pages.read)
  const statesFailure = readFailure(states.read)
  const offered =
    (publish !== undefined && pagesFailure !== "absent") ||
    (copies !== undefined && statesFailure !== "absent")
  return {
    offered,
    known,
    failed: pagesFailure === "failed" || statesFailure === "failed",
    busy: !maySend(states.change),
    retry,
    sync,
  }
}
