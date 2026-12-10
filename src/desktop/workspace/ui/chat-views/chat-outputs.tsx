import { useCallback, useEffect, useMemo, useRef, type ReactNode } from "react"
import { Download } from "lucide-react"
import { Tooltip } from "@nessa-ui/react/tooltip"
import { ArtifactDocument, artifactTitle } from "../artifacts/artifact-document"
import { ArtifactGlyph } from "../artifacts/artifact-glyph"
import { useArtifactText, versionOfFile } from "../artifacts/use-artifact"
import "../artifacts/artifacts.css"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  activateFileTab,
  closeFileTab,
  FileBrowser,
  openFileTab,
  pruneFileTabs,
  type FileBrowserFile,
} from "@nessa-ui/react/file-browser"
import { Button } from "@nessa-ui/react/button"
import { useReadHeldFile, useSaveHeldFile } from "../../../../conversation"
import { setArtifactChoices, setViewFileTabs } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import type { ArtifactChoices, FileTabs } from "../../model/chat-details"
import { artifactKindOf } from "../../model/artifacts"
import { artifactPageWidth } from "../../adapters/storage/artifact-preferences"
import type { FilePart } from "../../model/transcript"
import { publishedKeys } from "../chrome/chat-context"
import { useOutputsMenu } from "./outputs-menu"
import type { ViewFrame } from "./view-frame"

export function ChatOutputs({
  sessionId,
  tabs,
  choices,
  frame,
}: {
  sessionId: string
  tabs: FileTabs
  choices: ArtifactChoices
  frame: ViewFrame
}) {
  const dispatch = useWorkspaceDispatch()
  const transcript = useWorkspaceSelector((state) => selectTranscript(state, sessionId))
  const title = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const read = useReadHeldFile(sessionId)
  const keyed = useMemo(
    () => publishedKeys(transcript?.published ?? []),
    [transcript?.published],
  )
  const byId = useMemo(() => new Map(keyed.map(({ file, key }) => [key, file])), [keyed])
  const files = useMemo<FileBrowserFile[]>(
    () =>
      keyed.map(({ file, key }) => ({
        id: key,
        path: file.name,
        mimeType: file.mimeType,
        size: file.size,
        version: file.digest,
      })),
    [keyed],
  )
  const total = Math.max(transcript?.publishedTotal ?? 0, files.length)
  const shown = pruneFileTabs(tabs, new Set(byId.keys()))
  const set = (next: FileTabs) => {
    if (next !== tabs) dispatch(setViewFileTabs(next))
  }
  const reads = useOwnedReads(shown)
  const load = (id: string) => {
    const file = byId.get(id)
    if (!file || !read) return Promise.reject(new Error("This file is not held here"))
    return reads.run(id, (signal) => read(file, signal))
  }
  const active = shown.active ? byId.get(shown.active) : undefined
  const { menu, dialogs } = useOutputsMenu({ sessionId, file: active })
  const kind = active ? artifactKindOf(active) : undefined
  const [width] = artifactPageWidth.usePreference()
  const onChoices = useCallback(
    (next: Partial<ArtifactChoices>) => dispatch(setArtifactChoices(next)),
    [dispatch],
  )
  const open = (id: string) => set(openFileTab(shown, id))
  const list = (
    <OutputsList
      sessionId={sessionId}
      files={keyed}
      active={shown.active}
      onOpen={open}
    />
  )
  return (
    <>
      <FileBrowser
        files={files}
        total={total}
        open={shown.open}
        active={shown.active}
        onOpen={open}
        onClose={(id) => set(closeFileTab(shown, id))}
        onActivate={(id) => set(activateFileTab(shown, id))}
        load={load}
        label="Outputs"
      >
        {({ preview }) => {
          const view = (heading: ReactNode, end: ReactNode, body: ReactNode) => (
            <FocusView
              open
              onOpenChange={(next) => {
                if (!next) frame.onClose()
              }}
              title="Outputs"
              description={title}
              className="chat-outputs-view"
              data-outputs-view=""
              data-file-kind={active ? extension(active.name) : undefined}
              data-artifact-output={kind === "file" ? undefined : kind}
              data-artifact-view={kind === "file" ? undefined : active?.artifactId}
              data-artifact-width={kind === "document" ? width : undefined}
              sidebar={{
                content: list,
                label: "Files",
                available: true,
                hidden: frame.sidebarHidden,
                onHiddenChange: frame.onSidebarHiddenChange,
              }}
              menu={menu}
              sideChat={frame.sideChat}
              toolbar={
                <div className="artifact-toolbar">
                  {heading}
                  <span className="artifact-toolbar-spacer" />
                  {end}
                  {active ? <SaveOutput sessionId={sessionId} file={active} /> : null}
                </div>
              }
            >
              {body}
            </FocusView>
          )
          if (active && kind !== "file" && kind !== undefined)
            return (
              <ArtifactDocument
                key={active.artifactId}
                sessionId={sessionId}
                artifactId={active.artifactId}
                file={active}
                choices={choices}
                onChoices={onChoices}
              >
                {({ title: heading, actions, body, note }) =>
                  view(
                    <span className="artifact-toolbar-title">{heading}</span>,
                    <>
                      {note}
                      {actions}
                    </>,
                    body,
                  )
                }
              </ArtifactDocument>
            )
          return view(
            <span className="artifact-toolbar-title">{active?.name ?? ""}</span>,
            null,
            preview,
          )
        }}
      </FileBrowser>
      {dialogs}
    </>
  )
}

function OutputsList({
  sessionId,
  files,
  active,
  onOpen,
}: {
  sessionId: string
  files: readonly { file: FilePart; key: string }[]
  active: string | null
  onOpen: (id: string) => void
}) {
  if (files.length === 0) return <p className="chat-outputs-empty">No files yet.</p>
  return (
    <ul className="chat-outputs-list" aria-label="Outputs">
      {files.map(({ file, key }) => {
        const kind = artifactKindOf(file)
        return (
          <li key={key}>
            <button
              type="button"
              className="chat-outputs-row"
              data-output-row={file.name}
              aria-current={active === key || undefined}
              onClick={() => onOpen(key)}
            >
              <ArtifactGlyph
                kind={
                  kind === "document" ? "markdown" : kind === "page" ? "html" : "file"
                }
                className="chat-outputs-row-icon"
              />
              <span className="chat-outputs-row-text">
                {kind === "file" ? (
                  <span className="chat-outputs-row-name">{file.name}</span>
                ) : (
                  <ArtifactRowTitle sessionId={sessionId} file={file} />
                )}
                <span className="chat-outputs-row-kind">{kindLabel(file)}</span>
              </span>
            </button>
          </li>
        )
      })}
    </ul>
  )
}

function ArtifactRowTitle({ sessionId, file }: { sessionId: string; file: FilePart }) {
  const key = useMemo(
    () => ({ sessionId, artifactId: file.artifactId }),
    [sessionId, file.artifactId],
  )
  const version = useMemo(() => versionOfFile(file), [file])
  const { text } = useArtifactText(key, version)
  return (
    <span className="chat-outputs-row-name">
      {artifactTitle(file.name, text, artifactKindOf(file))}
    </span>
  )
}

function kindLabel(file: FilePart): string {
  const kind = artifactKindOf(file)
  if (kind === "document") return "Document"
  if (kind === "page") return "Page"
  return extension(file.name).toUpperCase() || "File"
}

export function useOwnedReads(tabs: FileTabs) {
  const live = useRef(new Map<string, AbortController>())
  const kept = [...tabs.open, ...(tabs.active ? [tabs.active] : [])].join("\n")
  useEffect(() => {
    const keep = new Set(kept.split("\n"))
    for (const [id, controller] of live.current)
      if (!keep.has(id)) {
        controller.abort()
        live.current.delete(id)
      }
  }, [kept])
  const mounted = useRef(false)
  useEffect(() => {
    const reads = live.current
    mounted.current = true
    return () => {
      mounted.current = false
      setTimeout(() => {
        if (mounted.current) return
        for (const controller of reads.values()) controller.abort()
        reads.clear()
      })
    }
  }, [])
  return {
    run<T>(id: string, start: (signal: AbortSignal) => Promise<T>): Promise<T> {
      live.current.get(id)?.abort()
      const controller = new AbortController()
      live.current.set(id, controller)
      return start(controller.signal).finally(() => {
        if (live.current.get(id) === controller) live.current.delete(id)
      })
    },
  }
}

function SaveOutput({ sessionId, file }: { sessionId: string; file: FilePart }) {
  const { saving, save } = useSaveHeldFile(sessionId, file, file.name)
  if (!save) return null
  return (
    <Tooltip side="bottom">
      <Button
        variant="ghost"
        size="icon"
        className="artifact-action"
        label={saving.state === "failed" ? "Not saved · Try again" : "Save a copy…"}
        data-output-save=""
        disabled={saving.state === "saving"}
        onClick={save}
      >
        <Download />
      </Button>
    </Tooltip>
  )
}

function extension(name: string): string {
  const dot = name.lastIndexOf(".")
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ""
}
