import { useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { Code, Download } from "lucide-react"
import { DropdownMenuItem } from "@nessa-ui/react/dropdown-menu"
import { Tooltip } from "@nessa-ui/react/tooltip"
import { ArtifactDocument } from "../artifacts/artifact-pane"
import { ArtifactGlyph } from "../artifacts/artifact-glyph"
import { artifactKind, type ArtifactMode } from "../artifacts/open-artifact"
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
import { setViewFileTabs } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import type { FileTabs } from "../../model/chat-details"
import type { FilePart } from "../../model/transcript"
import { publishedKeys } from "../chrome/chat-context"
import { useOutputsMenu } from "./outputs-menu"
import type { ViewFrame } from "./view-frame"

export function ChatOutputs({
  sessionId,
  tabs,
  frame,
}: {
  sessionId: string
  tabs: FileTabs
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
  const [modes, setModes] = useState<Readonly<Record<string, ArtifactMode>>>({})
  const activeId = shown.active ?? undefined
  const mode: ArtifactMode = (activeId && modes[activeId]) || "viewing"
  const setMode = (next: ArtifactMode) => {
    if (activeId) setModes({ ...modes, [activeId]: next })
  }
  const kind = active ? artifactKind(active) : undefined
  const list = (
    <OutputsList
      files={keyed}
      active={activeId}
      onOpen={(id) => set(openFileTab(shown, id))}
    />
  )
  return (
    <>
      <FileBrowser
        files={files}
        total={total}
        open={shown.open}
        active={shown.active}
        onOpen={(id) => set(openFileTab(shown, id))}
        onClose={(id) => set(closeFileTab(shown, id))}
        onActivate={(id) => set(activateFileTab(shown, id))}
        load={load}
        label="Outputs"
      >
        {({ tabs: tabStrip, preview }) => {
          const view = (
            toolbarEnd: ReactNode,
            body: ReactNode,
            extraMenu?: ReactNode,
            leading?: ReactNode,
          ) => (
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
              data-artifact-output={kind}
              sidebar={{
                content: list,
                label: "Files",
                available: true,
                hidden: frame.sidebarHidden,
                onHiddenChange: frame.onSidebarHiddenChange,
              }}
              menu={
                <>
                  {extraMenu}
                  {menu}
                </>
              }
              sideChat={frame.sideChat}
              toolbar={
                <div className="artifact-toolbar">
                  {leading}
                  <div className="chat-outputs-tabs">{tabStrip}</div>
                  <span className="artifact-toolbar-spacer" />
                  {toolbarEnd}
                  {active ? <SaveOutput sessionId={sessionId} file={active} /> : null}
                  {active ? (
                    <span className="artifact-toolbar-divider" aria-hidden="true" />
                  ) : null}
                </div>
              }
            >
              {body}
            </FocusView>
          )
          if (active && kind)
            return (
              <ArtifactDocument
                key={activeId}
                sessionId={sessionId}
                file={active}
                mode={mode}
                onModeChange={setMode}
              >
                {({ actions, body, outlineButton }) =>
                  view(
                    actions,
                    body,
                    kind === "html" ? (
                      <DropdownMenuItem
                        onSelect={() =>
                          setMode(mode === "editing" ? "viewing" : "editing")
                        }
                      >
                        <Code />
                        {mode === "editing" ? "Hide source" : "View source"}
                      </DropdownMenuItem>
                    ) : null,
                    outlineButton,
                  )
                }
              </ArtifactDocument>
            )
          return view(null, preview)
        }}
      </FileBrowser>
      {dialogs}
    </>
  )
}

function OutputsList({
  files,
  active,
  onOpen,
}: {
  files: readonly { file: FilePart; key: string }[]
  active: string | undefined
  onOpen: (id: string) => void
}) {
  if (files.length === 0) return <p className="chat-outputs-empty">No files yet.</p>
  return (
    <ul className="chat-outputs-list" aria-label="Outputs">
      {files.map(({ file, key }) => (
        <li key={key}>
          <button
            type="button"
            className="chat-outputs-row"
            aria-current={active === key || undefined}
            onClick={() => onOpen(key)}
          >
            <ArtifactGlyph
              kind={artifactKind(file) ?? "file"}
              className="chat-outputs-row-icon"
            />
            <span className="chat-outputs-row-name">{file.name}</span>
          </button>
        </li>
      ))}
    </ul>
  )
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
