import { useCallback, useEffect, useMemo, useRef } from "react"
import { useCloudSources, useHeld } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { CopiesChange, CopiesStanding, CopyState } from "../../cloud/model/copies"
import { maySend } from "../../cloud/model/held"
import type { PageLink } from "../../publish/model/page"
import type { Shown } from "../../teams/model/team-reads"
import { placeReads } from "../application/place-reads"
import {
  syncingOn,
  type Answered,
  type Part,
  type PlacesKnown,
} from "../model/library-where"
import type { LibraryRow } from "../model/library-row"
import { readFailure, useChangeFailure, useSettled } from "./change-failure"

export interface ArtifactPlaces {
  readonly offered: boolean
  readonly syncing: boolean | undefined
  readonly known: PlacesKnown
  readonly unread: boolean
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
  const told = useChangeFailure("library:sync", titleOf)
  const states = useHeld<Answered<CopyState>, CopiesChange>("library-copies", {
    read: () => (copyReads ? copyReads.read() : Promise.resolve(nothing)),
    ...(copies && copyReads
      ? {
          change: async (requestId, change) => {
            try {
              await told(change, () => copies.change(requestId, change))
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
  const standing = useHeld<CopiesStanding | null>("library-syncing", {
    read: () => (copies ? copies.standing() : Promise.resolve(null)),
    ...(copies ? { follow: (changed) => copies.follow(changed) } : {}),
  })
  const { reread, send, dismiss } = states
  const rereadPages = pages.reread
  const refsKey = refs.map(artifactRefKey).join("\n")
  useEffect(() => {
    if (pageReads) rereadPages()
    if (copyReads) reread()
  }, [pageReads, rereadPages, copyReads, reread, refsKey])
  useSettled(states.change, dismiss)
  const retry = useCallback(() => {
    rereadPages()
    reread()
  }, [rereadPages, reread])
  const sync = useCallback(
    (artifact: ArtifactRef, on: boolean) => void send({ kind: "keep_one", artifact, on }),
    [send],
  )
  const pagesPart = partOf(publish !== undefined, pages.read)
  const copiesPart = partOf(copies !== undefined, states.read)
  const known = useMemo(
    () => ({ pages: pagesPart, copies: copiesPart }),
    [pagesPart, copiesPart],
  )
  const account = standing.read.kind === "read" ? standing.read.value : null
  return {
    offered: pagesPart !== "absent" || copiesPart !== "absent",
    syncing: account === null ? undefined : syncingOn(account.state),
    known,
    unread: readFailure(pages.read) === "failed" || readFailure(states.read) === "failed",
    busy: !maySend(states.change),
    retry,
    sync,
  }
}

function partOf<V>(there: boolean, read: Shown<Answered<V>>): Part<V> {
  if (!there || readFailure(read) === "absent") return "absent"
  return read.kind === "read" ? read.value : undefined
}
