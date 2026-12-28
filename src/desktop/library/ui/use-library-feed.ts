import { artifactBounds } from "@nessa/client/internal"
import { useCallback, useContext, useEffect, useMemo, useReducer, useRef } from "react"
import { useArtifactPorts } from "../../workspace/ui/artifacts/use-artifact"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { LibraryHost } from "../library-host"
import { selectChannels } from "../../workspace/adapters/store/selectors"
import { LibraryRefused } from "../../workspace/model/artifact-library"
import { keptRows } from "../model/library-kept"
import { askFor, LIBRARY_PAGE, type LibraryQuestion } from "../model/library-ask"
import {
  noFeed,
  requestOf,
  staleCursor,
  stepLibraryFeed,
  toFetch,
  type LibraryFeed,
  type LibraryTarget,
} from "../model/library-feed"
import { useKeptDocs } from "./use-kept-docs"

const nowhere: readonly string[] = []

export interface LibraryFeedView {
  readonly feed: LibraryFeed
  readonly wantMore: () => void
  readonly refresh: () => void
}

export function useLibraryFeed(
  question: LibraryQuestion,
  gateways: readonly string[],
  away: readonly string[] = nowhere,
): LibraryFeedView {
  const { source, liveDocs } = useArtifactPorts()
  const kept = useKeptDocs(liveDocs, away)
  const channels = useWorkspaceSelector(selectChannels)
  const [feed, dispatch] = useReducer(stepLibraryFeed, noFeed)
  const held = useRef({ question, targets: [] as readonly LibraryTarget[] })
  const targets = useMemo(
    (): readonly LibraryTarget[] => [
      ...gateways.map((gatewayId) => ({
        gatewayId,
        ask: askFor(question, gatewayId, channels, artifactBounds.libraryQueryCharacters),
      })),
      ...away
        .map((gatewayId) => ({
          gatewayId,
          ask: null,
          kept: keptRows(question, kept, gatewayId),
        }))
        .filter(({ kept: rows }) => rows.length > 0),
    ],
    [question, gateways, channels, away, kept],
  )
  const targetsKey = JSON.stringify(targets)
  held.current = { question, targets }

  const ask = useCallback((keep: boolean) => {
    const { question: now, targets: on } = held.current
    dispatch({ type: "asked", question: now, gateways: on, keep })
  }, [])

  const askedFor = useRef<LibraryQuestion>(undefined)
  useEffect(() => {
    const isSame = askedFor.current === held.current.question
    askedFor.current = held.current.question
    ask(isSame)
  }, [ask, targetsKey])

  const { shown } = useContext(LibraryHost)
  const wasShown = useRef(shown)
  useEffect(() => {
    if (shown && !wasShown.current) ask(true)
    wasShown.current = shown
  }, [ask, shown])

  useEffect(() => {
    const refresh = () => ask(true)
    window.addEventListener("focus", refresh)
    return () => window.removeEventListener("focus", refresh)
  }, [ask])

  useEffect(() => {
    if (staleCursor(feed)) ask(true)
  }, [feed, ask])

  useEffect(() => {
    for (const gateway of toFetch(feed)) {
      const asked = feed.asked
      const gatewayId = gateway.gatewayId
      dispatch({ type: "fetching", asked, gatewayId })
      const wire = requestOf(gateway)
      if (wire === null) continue
      if (!source) {
        dispatch({ type: "refused", asked, gatewayId, refusal: "unavailable" })
        continue
      }
      source.library(gatewayId, wire).then(
        (page) => dispatch({ type: "answered", asked, gatewayId, page }),
        (error: unknown) =>
          dispatch({
            type: "refused",
            asked,
            gatewayId,
            refusal: error instanceof LibraryRefused ? error.refusal : "failed",
          }),
      )
    }
  }, [feed, source])

  const wantMore = useCallback(
    () => dispatch({ type: "wantMore", rows: LIBRARY_PAGE }),
    [],
  )
  const refresh = useCallback(() => ask(true), [ask])
  return useMemo(() => ({ feed, wantMore, refresh }), [feed, wantMore, refresh])
}
