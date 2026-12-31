import { useEffect, useMemo, useReducer, useState, useSyncExternalStore } from "react"
import { artifactPorts, type ArtifactPorts } from "../../adapters/store/artifact-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import {
  applyArtifactNews,
  artifactReadsWanted,
  nothingShown,
  type ArtifactShown,
} from "../../model/artifact-view"
import { useReadHeldFile } from "../../../../conversation"
import {
  ArtifactRefused,
  artifactHolder,
  artifactTextOf,
  type ArtifactKey,
  type ArtifactVersion,
} from "../../model/artifacts"
import type { DraftState } from "../../model/artifact-draft"
import type { FilePart } from "../../model/transcript"

export function useArtifactPorts(): ArtifactPorts {
  const dispatch = useWorkspaceDispatch()
  return useMemo(() => dispatch(artifactPorts()), [dispatch])
}

export function useArtifactKey({
  gatewayId,
  artifactId,
  sessionId,
}: {
  gatewayId: string
  artifactId: string
  sessionId: string | undefined
}): ArtifactKey {
  return useMemo(
    () => ({ gatewayId, artifactId, ...(sessionId ? { sessionId } : {}) }),
    [gatewayId, artifactId, sessionId],
  )
}

export function useMarkOpened(key: ArtifactKey): void {
  const { source } = useArtifactPorts()
  useEffect(() => {
    void source?.opened(key)
  }, [source, key])
}

export function versionOfFile(file: FilePart): ArtifactVersion {
  return {
    artifactId: file.artifactId,
    version: file.version,
    name: file.name,
    ...(file.title === undefined ? {} : { title: file.title }),
    digest: file.digest,
    mediaType: file.mediaType,
    size: file.size,
    author: { kind: "agent", person: "" },
    recordedAt: 0,
  }
}

export function useArtifactText(
  key: ArtifactKey | undefined,
  version: ArtifactVersion | undefined,
) {
  const read = useReadHeldFile(key && artifactHolder(key))
  const [held, setHeld] = useState<{ version: ArtifactVersion; text: string }>()
  const [failedDigest, setFailedDigest] = useState<string>()
  const digest = version?.digest
  useEffect(() => {
    if (!version || !read) return
    const controller = new AbortController()
    read(version, controller.signal)
      .then(async (blob) => artifactTextOf(await blob.arrayBuffer()))
      .then((text) => {
        if (!controller.signal.aborted) {
          setFailedDigest(undefined)
          setHeld({ version, text })
        }
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailedDigest(version.digest)
      })
    return () => controller.abort()
  }, [version, read])
  const failed = digest !== undefined && failedDigest === digest
  const shown =
    !failed && held && held.version.artifactId === version?.artifactId ? held : undefined
  return {
    text: shown?.text,
    heldVersion: shown?.version,
    failed,
  }
}

type Read = "version" | "comments"

export function useArtifact(key: ArtifactKey, fallback: FilePart | undefined) {
  const { source, changes } = useArtifactPorts()
  const [shown, apply] = useReducer(applyArtifactNews, nothingShown)
  const [unavailable, setUnavailable] = useState<ReadonlySet<Read>>(new Set())
  const [asked, ask] = useReducer((count: number) => count + 1, 0)
  const [commentsAsked, askComments] = useReducer((count: number) => count + 1, 0)
  const [commentsRead, setCommentsRead] = useState(-1)
  const [editable, setEditable] = useState(key.sessionId !== undefined)
  const { sessionId } = key
  const chatListed = useWorkspaceSelector(
    (root) => sessionId !== undefined && selectSession(root, sessionId) !== undefined,
  )
  useEffect(() => {
    if (!source) return
    let live = true
    source
      .newest(key)
      .then(({ version, named, edits, change, editable }) => {
        if (!live) return
        setEditable(editable)
        apply({ kind: "version", change, version, named, edits })
        setUnavailable((before) => withoutRead(before, "version"))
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
  }, [source, key, asked, chatListed])
  useEffect(() => {
    if (!source) return
    let live = true
    source
      .comments(key)
      .then(({ comments, change }) => {
        if (!live) return
        apply({ kind: "comments", change, comments })
        setUnavailable((before) => withoutRead(before, "comments"))
        setCommentsRead(commentsAsked)
      })
      .catch(() => {
        if (!live) return
        setUnavailable((before) => new Set([...before, "comments"]))
        setCommentsRead(commentsAsked)
      })
    return () => {
      live = false
    }
  }, [source, key, commentsAsked])
  const latest = useLatest(shown)
  useEffect(() => {
    if (!changes) return
    return changes.follow(key, (change) => {
      if (change.kind === "removed") ask()
      else {
        const wanted = artifactReadsWanted(latest.current, change.change)
        if (wanted.version) ask()
        if (wanted.comments) askComments()
      }
    })
  }, [changes, key, latest])
  const inChat = useWorkspaceSelector((root) =>
    sessionId === undefined
      ? undefined
      : selectTranscript(root, sessionId)?.published?.find(
          (file) => file.artifactId === key.artifactId,
        )?.version,
  )
  const behindChat =
    shown.version !== undefined && inChat !== undefined && inChat > shown.version.version
  useEffect(() => {
    if (behindChat) ask()
  }, [behindChat, inChat])
  const without = useMemo(() => fallback && versionOfFile(fallback), [fallback])
  const version = shown.version ?? (unavailable.has("version") ? without : undefined)
  return {
    shown,
    version,
    comments: shown.comments,
    commentsChange: shown.commentsChange,
    relistComments: askComments,
    commentsOffered: !unavailable.has("comments"),
    commentsSettled: commentsRead === commentsAsked && !unavailable.has("comments"),
    gone: shown.gone,
    editable,
    reread: ask,
  }
}

function withoutRead(before: ReadonlySet<Read>, read: Read): ReadonlySet<Read> {
  if (!before.has(read)) return before
  const after = new Set(before)
  after.delete(read)
  return after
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
