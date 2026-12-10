import { useEffect, useMemo, useReducer, useState, useSyncExternalStore } from "react"
import { artifactPorts, type ArtifactPorts } from "../../adapters/store/artifact-commands"
import { useWorkspaceDispatch } from "../../adapters/store/hooks"
import {
  applyArtifactNews,
  artifactNewsWanted,
  nothingShown,
  type ArtifactShown,
} from "../../model/artifact-view"
import {
  ArtifactRefused,
  type ArtifactKey,
  type ArtifactVersion,
} from "../../model/artifacts"
import type { DraftState } from "../../model/artifact-draft"
import type { FilePart } from "../../model/transcript"

export function useArtifactPorts(): ArtifactPorts {
  const dispatch = useWorkspaceDispatch()
  return useMemo(() => dispatch(artifactPorts()), [dispatch])
}

export function versionOfFile(file: FilePart): ArtifactVersion {
  return {
    artifactId: file.artifactId,
    version: file.version,
    name: file.name,
    digest: file.digest,
    mimeType: file.mimeType,
    size: file.size,
    author: { kind: "agent", person: "" },
    recordedAt: 0,
  }
}

const texts = new Map<string, string>()
const textListeners = new Set<() => void>()
let textRevision = 0
const subscribeTexts = (listener: () => void) => {
  textListeners.add(listener)
  return () => {
    textListeners.delete(listener)
  }
}

export function useArtifactText(
  key: ArtifactKey | undefined,
  version: ArtifactVersion | undefined,
) {
  const { source } = useArtifactPorts()
  useSyncExternalStore(subscribeTexts, () => textRevision)
  const [failed, setFailed] = useState<string>()
  const digest = version?.digest
  const held = digest ? texts.get(digest) : undefined
  useEffect(() => {
    if (!key || !version || held !== undefined || !source) return
    const controller = new AbortController()
    source
      .text(key, version, controller.signal)
      .then((text) => {
        texts.set(version.digest, text)
        textRevision += 1
        for (const listener of textListeners) listener()
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed(version.digest)
      })
    return () => controller.abort()
  }, [key, version, held, source])
  return { text: held, failed: digest !== undefined && failed === digest }
}

type Read = "version" | "comments"

export function useArtifact(key: ArtifactKey, fallback: FilePart | undefined) {
  const { source } = useArtifactPorts()
  const [shown, apply] = useReducer(applyArtifactNews, nothingShown)
  const [unavailable, setUnavailable] = useState<ReadonlySet<Read>>(new Set())
  const [asked, ask] = useReducer((count: number) => count + 1, 0)
  const [commentsAsked, askComments] = useReducer((count: number) => count + 1, 0)
  const { sessionId, artifactId } = key
  useEffect(() => {
    if (!source) return
    let live = true
    source
      .newest({ sessionId, artifactId })
      .then(({ version, change }) => {
        if (live) apply({ kind: "version", change, version })
      })
      .catch((error: unknown) => {
        if (!live) return
        if (error instanceof ArtifactRefused && error.refusal === "not-found")
          apply({ kind: "gone" })
        else setUnavailable((before) => new Set([...before, "version"]))
      })
    return () => {
      live = false
    }
  }, [source, sessionId, artifactId, asked])
  useEffect(() => {
    if (!source) return
    let live = true
    source
      .comments({ sessionId, artifactId })
      .then(({ comments, change }) => {
        if (live) apply({ kind: "comments", change, comments })
      })
      .catch(() => {
        if (live) setUnavailable((before) => new Set([...before, "comments"]))
      })
    return () => {
      live = false
    }
  }, [source, sessionId, artifactId, commentsAsked])
  const latest = useLatest(shown)
  useEffect(() => {
    if (!source) return
    return source.follow(sessionId, (change) => {
      if (change.key.artifactId !== artifactId) return
      if (change.kind === "removed") apply({ kind: "gone" })
      else if (artifactNewsWanted(latest.current, change))
        if (change.kind === "version") ask()
        else askComments()
    })
  }, [source, sessionId, artifactId, latest])
  const version =
    shown.version ??
    (unavailable.has("version") && fallback ? versionOfFile(fallback) : undefined)
  return {
    shown,
    version,
    comments: shown.comments,
    commentsOffered: !unavailable.has("comments"),
    gone: shown.gone,
    reread: ask,
  }
}

function useLatest(shown: ArtifactShown) {
  const [box] = useState(() => ({ current: shown }))
  box.current = shown
  return box
}

export function useArtifactDraft(key: ArtifactKey): {
  readonly draft: DraftState | undefined
  readonly loaded: boolean
} {
  const { drafts } = useArtifactPorts()
  const subscribe = useMemo(
    () => (listener: () => void) => drafts?.follow(key, listener) ?? (() => undefined),
    [drafts, key],
  )
  const draft = useSyncExternalStore(subscribe, () => drafts?.current(key))
  const loaded = useSyncExternalStore(subscribe, () => drafts?.loaded(key) ?? true)
  return { draft, loaded }
}
