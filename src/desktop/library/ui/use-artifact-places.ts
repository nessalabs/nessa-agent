import { useCallback, useEffect, useMemo, useRef } from "react"
import { useCloudSources, useHeld } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CopiesChange, CopyState } from "../../cloud/model/copies"
import { maySend } from "../../cloud/model/held"
import type { PageLink } from "../../publish/model/page"
import { placeReads } from "../application/place-reads"
import type { Answered, PlacesKnown } from "../model/library-where"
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

const nothing: Answered<never> = new Map()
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
  const pageReads = useMemo(
    () =>
      publish
        ? placeReads<PageLink>(publish.publishedAmong, () => wanted.current)
        : undefined,
    [publish],
  )
  const copyReads = useMemo(
    () =>
      copies ? placeReads<CopyState>(copies.statesOf, () => wanted.current) : undefined,
    [copies],
  )
  const pages = useHeld<Answered<PageLink>>("library-pages", {
    read: () => (pageReads ? pageReads.read() : Promise.resolve(nothing)),
    ...(publish && pageReads
      ? {
          follow: (changed) =>
            publish.follow(() => {
              pageReads.forget()
              changed()
            }),
        }
      : {}),
  })
  const states = useHeld<Answered<CopyState>, CopiesChange>("library-copies", {
    read: () => (copyReads ? copyReads.read() : Promise.resolve(nothing)),
    ...(copies && copyReads
      ? {
          change: async (requestId, change) => {
            try {
              await copies.change(requestId, change)
            } finally {
              copyReads.forget()
            }
          },
          follow: (changed) =>
            copies.follow(() => {
              copyReads.forget()
              changed()
            }),
        }
      : {}),
  })
  const { reread, send, dismiss } = states
  const rereadPages = pages.reread
  const refsKey = refs.map(artifactRefKey).join("\n")
  useEffect(() => {
    if (pageReads) rereadPages()
    if (copyReads) reread()
  }, [pageReads, rereadPages, copyReads, reread, refsKey])
  useChangeFailure("library:sync", states.change, titleOf, dismiss)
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
