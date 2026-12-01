import { useEffect, useMemo, useRef } from "react"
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
import { agentName, agentOf } from "../../model/workspace-index"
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
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  const title = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const read = useReadHeldFile(sessionId)
  const keyed = useMemo(
    () => publishedKeys(transcript?.published ?? []),
    [transcript?.published],
  )
  const byId = useMemo(() => new Map(keyed.map(({ file, key }) => [key, file])), [keyed])
  const publisher = model ? agentName(agentOf(model)) : undefined
  const files = useMemo<FileBrowserFile[]>(
    () =>
      keyed.map(({ file, key }) => ({
        id: key,
        path: file.name,
        mimeType: file.mimeType,
        size: file.size,
        version: file.digest,
        ...(publisher ? { meta: `Published by ${publisher}` } : {}),
      })),
    [keyed, publisher],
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
        actions={(id) => <OutputActions sessionId={sessionId} file={byId.get(id)} />}
        label="Outputs"
      >
        {({ tree, tabs: tabStrip, preview }) => (
          <FocusView
            open
            onOpenChange={(next) => {
              if (!next) frame.onClose()
            }}
            title="Outputs"
            description={title}
            data-outputs-view=""
            data-file-kind={active ? extension(active.name) : undefined}
            sidebar={{
              content: tree,
              label: "Files",
              available: true,
              hidden: frame.sidebarHidden,
              onHiddenChange: frame.onSidebarHiddenChange,
            }}
            menu={menu}
            sideChat={frame.sideChat}
            toolbar={tabStrip}
          >
            {preview}
          </FocusView>
        )}
      </FileBrowser>
      {dialogs}
    </>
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

function OutputActions({
  sessionId,
  file,
}: {
  sessionId: string
  file: FilePart | undefined
}) {
  if (!file) return null
  return <SaveOutput sessionId={sessionId} file={file} />
}

function SaveOutput({ sessionId, file }: { sessionId: string; file: FilePart }) {
  const { saving, save } = useSaveHeldFile(sessionId, file, file.name)
  if (!save) return null
  return (
    <Button
      variant="ghost"
      size="sm"
      data-output-save=""
      disabled={saving.state === "saving"}
      onClick={save}
    >
      {saving.state === "failed" ? "Not saved · Try again" : "Save…"}
    </Button>
  )
}

function extension(name: string): string {
  const dot = name.lastIndexOf(".")
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : ""
}
