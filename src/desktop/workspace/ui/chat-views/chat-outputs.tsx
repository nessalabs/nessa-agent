import { outputsAt } from "../../application/workspace-state"
import { useCallback, useEffect, useMemo, useRef, type ReactNode } from "react"
import { ArtifactDocument } from "../artifacts/artifact-document"
import { FileGlyph } from "../../../ui/file-glyph/file-glyph"
import "../artifacts/artifacts.css"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  activateFileTab,
  closeFileTab,
  FileBrowser,
  FileBrowserMarkdown,
  openFileTab,
  pruneFileTabs,
  type FileBrowserFile,
  type FileBrowserProps,
} from "@nessa-ui/react/file-browser"
import {
  agentMarkdownElements,
  isVideoFile,
  useReadHeldFile,
} from "../../../../conversation"
import { setArtifactChoices, setViewFileTabs } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import type { ArtifactChoices, FileTabs } from "../../model/chat-details"
import { artifactKindOf, artifactTitleOf } from "../../model/artifacts"
import { extensionOf } from "../../model/output-actions"
import { artifactPageWidth } from "../../adapters/storage/artifact-preferences"
import type { FilePart } from "../../model/transcript"
import { ListRow } from "../../../ui/list-row"
import { publishedKeys } from "../chrome/chat-context"
import { DropdownMenuItems } from "../../../ui/menu"
import { useOutputsMenu } from "./outputs-menu"
import type { ViewFrame } from "./view-frame"
import { SaveFileButton, SaveHeldFile } from "./save-held-file"

const outputRenderers: FileBrowserProps["renderers"] = {
  markdown: (props) => (
    <FileBrowserMarkdown {...props} components={agentMarkdownElements} />
  ),
}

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
        mimeType: file.mediaType,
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
  const activeId = active?.artifactId
  const gatewayId = useWorkspaceSelector((state) => outputsAt(state.workspace, sessionId))
  const artifact = useMemo(
    () =>
      activeId === undefined ? undefined : { gatewayId, artifactId: activeId, sessionId },
    [gatewayId, sessionId, activeId],
  )
  const { menu, dialogs } = useOutputsMenu({
    gatewayId,
    sessionId,
    file: active,
  })
  const kind = active ? artifactKindOf(active) : undefined
  const [width] = artifactPageWidth.usePreference()
  const onChoices = useCallback(
    (next: Partial<ArtifactChoices>) => dispatch(setArtifactChoices(next)),
    [dispatch],
  )
  const open = (id: string) => set(openFileTab(shown, id))
  const list = (
    <OutputsList
      files={keyed}
      total={total}
      unread={transcript?.publishedUnread === true}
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
        renderers={outputRenderers}
        label="Outputs"
      >
        {({ preview }) => {
          const view = (
            heading: ReactNode,
            end: ReactNode,
            body: ReactNode,
            onEscape?: (event: KeyboardEvent) => void,
            saveShown?: ReactNode,
            leading?: ReactNode,
          ) => (
            <FocusView
              container={frame.container}
              open
              onOpenChange={(next) => {
                if (!next) frame.onClose()
              }}
              onEscapeKeyDown={onEscape}
              title="Outputs"
              className="chat-outputs-view"
              data-outputs-view=""
              data-file-kind={active ? extensionOf(active.name) : undefined}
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
              menu={menu ? <DropdownMenuItems>{menu}</DropdownMenuItems> : null}
              sideChat={frame.sideChat}
              toolbar={
                <div className="artifact-toolbar">
                  {leading}
                  {heading}
                  <span className="artifact-toolbar-spacer" />
                  {end}
                  {saveShown}
                </div>
              }
            >
              {body}
            </FocusView>
          )
          if (active && artifact && kind !== "file" && kind !== undefined)
            return (
              <ArtifactDocument
                key={active.artifactId}
                artifact={artifact}
                chat={sessionId}
                file={active}
                choices={choices}
                onChoices={onChoices}
              >
                {({ title: heading, actions, body, leading, note, onEscape, saving }) =>
                  view(
                    <span className="artifact-toolbar-title">{heading}</span>,
                    <>
                      {note}
                      {actions}
                    </>,
                    body,
                    onEscape,
                    <SaveFileButton {...saving} data-output-save="" />,
                    leading,
                  )
                }
              </ArtifactDocument>
            )
          return view(
            <span className="artifact-toolbar-title">
              {active?.title ?? active?.name ?? ""}
            </span>,
            null,
            preview,
            undefined,
            active ? (
              <SaveHeldFile
                sessionId={sessionId}
                file={active}
                name={active.name}
                data-output-save=""
              />
            ) : null,
            null,
          )
        }}
      </FileBrowser>
      {dialogs}
    </>
  )
}

function OutputsList({
  files,
  total,
  unread,
  active,
  onOpen,
}: {
  files: readonly { file: FilePart; key: string }[]
  total: number
  unread: boolean
  active: string | null
  onOpen: (id: string) => void
}) {
  if (files.length === 0)
    return (
      <p className="chat-outputs-empty">
        {unread ? "Files could not be read." : "No files yet."}
      </p>
    )
  return (
    <div className="chat-outputs-files">
      <ul className="chat-outputs-list" aria-label="Outputs">
        {files.map(({ file, key }) => {
          const kind = artifactKindOf(file)
          return (
            <li key={key}>
              <ListRow
                as="button"
                className="chat-outputs-row"
                data-output-row={file.name}
                aria-current={active === key || undefined}
                selected={active === key}
                onClick={() => onOpen(key)}
                leading={
                  <FileGlyph
                    kind={isVideoFile(file.mediaType) ? "video" : kind}
                    className="chat-outputs-row-icon"
                  />
                }
                title={kind === "file" ? file.name : artifactTitleOf(file)}
                description={kindLabel(file)}
              />
            </li>
          )
        })}
      </ul>
      {total > files.length ? (
        <p className="chat-outputs-total">{`Showing ${files.length} of ${total} files`}</p>
      ) : null}
    </div>
  )
}

function kindLabel(file: FilePart): string {
  const kind = artifactKindOf(file)
  if (kind === "document") return "Document"
  if (kind === "page") return "Page"
  if (kind === "dashboard") return "Dashboard"
  if (kind === "investigation") return "Investigation"
  if (isVideoFile(file.mediaType)) return "Video"
  return extensionOf(file.name).toUpperCase() || "File"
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
