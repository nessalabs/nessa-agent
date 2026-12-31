import { useCallback, useContext, useSyncExternalStore } from "react"
import {
  keepsNone,
  type KeepRefusal,
  type KeptPagesState,
  type PageToKeep,
} from "../application/kept-pages"
import { AgentPagesContext } from "./use-live-page"

const unheard = () => () => undefined
const none = () => keepsNone

const notKept: Readonly<Record<KeepRefusal["why"], string>> = {
  full: "No room. Close a kept page first",
  gone: "This page is no longer there",
  failed: "This page could not be kept. Try again",
}
const notClosed = "This page could not be closed. Try again"

export function useKeptPages() {
  const kept = useContext(AgentPagesContext)?.kept
  const state: KeptPagesState = useSyncExternalStore(
    kept?.subscribe ?? unheard,
    kept?.now ?? none,
  )
  const drop = useCallback((artifactId: string) => kept?.drop(artifactId), [kept])
  const dropRefused = (artifactId: string) =>
    state.refused.get(artifactId)?.ask === "drop" ? notClosed : undefined
  return { pages: state.pages, drop, dropRefused }
}

export function useKeepPage(page: PageToKeep) {
  const kept = useContext(AgentPagesContext)?.kept
  const state: KeptPagesState = useSyncExternalStore(
    kept?.subscribe ?? unheard,
    kept?.now ?? none,
  )
  if (!kept) return undefined
  const { artifactId, version } = page
  const isKept = state.pages.some(
    (each) => each.artifactId === artifactId && each.version === version,
  )
  const refusal = state.refused.get(artifactId)
  return {
    isKept,
    says: refusal?.ask === "keep" && !isKept ? notKept[refusal.why] : undefined,
    press: () => {
      if (!isKept) kept.keep(page)
    },
  }
}
