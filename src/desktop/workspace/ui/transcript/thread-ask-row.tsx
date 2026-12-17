import { useState } from "react"
import { ChevronDown, ChevronRight } from "lucide-react"
import { openArtifact } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { artifactTitleOf, type ArtifactAsk } from "../../model/artifacts"
import "./thread-ask-row.css"

/**
 * The person's ask from a comment thread, folded to one row that opens the
 * artifact at the thread; its words show when the row is unfolded. The
 * agent's one-line reply follows as usual, its steps folded.
 */
export function ThreadAskRow({
  sessionId,
  ask,
  text,
}: {
  sessionId: string
  ask: ArtifactAsk & { readonly commentId: string }
  text: string
}) {
  const dispatch = useWorkspaceDispatch()
  const name = useWorkspaceSelector(
    (state) =>
      selectTranscript(state, sessionId)?.published?.find(
        (file) => file.artifactId === ask.artifactId,
      )?.name,
  )
  const title = name ? artifactTitleOf(name) : "the artifact"
  const [open, setOpen] = useState(false)
  return (
    <div className="workspace-thread-ask">
      <div className="workspace-thread-ask-row">
        <button
          type="button"
          className="workspace-thread-ask-open"
          onClick={() =>
            dispatch(
              openArtifact({
                sessionId,
                artifactId: ask.artifactId,
                choices: { comments: true, thread: ask.commentId },
              }),
            )
          }
        >
          <span>Comment on ‘{title}’</span>
          <ChevronRight aria-hidden="true" />
        </button>
        {text ? (
          <button
            type="button"
            className="workspace-thread-ask-toggle"
            aria-expanded={open}
            aria-label={open ? "Hide the ask" : "Show the ask"}
            onClick={() => setOpen(!open)}
          >
            <ChevronDown aria-hidden="true" />
          </button>
        ) : null}
      </div>
      {open && text ? <p className="workspace-thread-ask-text">{text}</p> : null}
    </div>
  )
}
