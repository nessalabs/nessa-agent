import { useCallback, useEffect, useMemo, useReducer, useRef } from "react"
import { useArtifactPorts } from "../../workspace/ui/artifacts/use-artifact"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectChannels } from "../../workspace/adapters/store/selectors"
import { LibraryRefused } from "../../workspace/model/artifact-library"
import { askFor, LIBRARY_PAGE, type LibraryQuestion } from "../model/library-ask"
import {
  noFeed,
  staleCursor,
  stepLibraryFeed,
  toFetch,
  type LibraryFeed,
} from "../model/library-feed"

export interface LibraryFeedView {
  readonly feed: LibraryFeed
  readonly wantMore: () => void
  readonly refresh: () => void
}

export function useLibraryFeed(
  question: LibraryQuestion,
  gateways: readonly string[],
): LibraryFeedView {
  const { source } = useArtifactPorts()
  const channels = useWorkspaceSelector(selectChannels)
  const [feed, dispatch] = useReducer(stepLibraryFeed, noFeed)
  const held = useRef({ question, gateways, channels })
  held.current = { question, gateways, channels }
  const gatewaysKey = gateways.join("\n")
  const questionKey = JSON.stringify(question)

  const ask = useCallback((keep: boolean) => {
    const { question: now, gateways: on } = held.current
    dispatch({ type: "asked", question: now, gateways: on, keep })
  }, [])

  useEffect(() => {
    ask(false)
  }, [ask, questionKey, gatewaysKey])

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
      const cursor =
        gateway.next === "first" || gateway.next === null ? undefined : gateway.next
      const wire = askFor(feed.question, gatewayId, held.current.channels, cursor)
      if (wire === null || !source) {
        if (wire === null)
          dispatch({
            type: "answered",
            asked,
            gatewayId,
            page: { rows: [], whole: true },
          })
        else dispatch({ type: "refused", asked, gatewayId, refusal: "unavailable" })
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
