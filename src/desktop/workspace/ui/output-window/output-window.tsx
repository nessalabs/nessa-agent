import { useMemo } from "react"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FilePreview } from "@nessa-ui/react/file-preview"
import { agentFileRenderers } from "../../../../conversation"
import type { OutputWindowFile } from "../../../../host"
import "./output-window.css"

export function OutputWindow({ file }: { file: OutputWindowFile | null | undefined }) {
  const blob = useMemo(
    () => (file ? new File([file.bytes], file.name, { type: file.mimeType }) : undefined),
    [file],
  )
  return (
    <main
      className="output-window"
      data-output-window={file ? "shown" : file === null ? "gone" : "waiting"}
    >
      {blob ? (
        <FilePreview
          blob={blob}
          renderers={agentFileRenderers}
          className="output-window-preview"
        />
      ) : file === null ? (
        <EmptyState
          title="This file isn’t here any more"
          description="Open it again from the chat’s Outputs."
        />
      ) : null}
    </main>
  )
}
