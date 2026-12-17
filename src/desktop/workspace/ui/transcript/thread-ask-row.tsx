import { useKeptState } from "@nessa-ui/react/lib/kept-state"
import { ChevronRight } from "lucide-react"
import { openArtifact } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { artifactTitleOf, type ArtifactAsk } from "../../model/artifacts"
import "./thread-ask-row.css"

/**
 * The person's ask from a comment thread, folded to one row; unfolded, it
 * shows the ask's words and opens the artifact at the thread. The agent's
 * one-line reply follows as usual, its steps folded.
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
  const [open, setOpen] = useKeptState("thread-ask:open", false)
  return (
    <div className="workspace-thread-ask">
      <button
        type="button"
        className="workspace-thread-ask-toggle"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <span>Comment on ‘{title}’</span>
        <ChevronRight aria-hidden="true" />
      </button>
      {open ? (
        <div className="workspace-thread-ask-body">
          {text ? <p className="workspace-thread-ask-text">{text}</p> : null}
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
            Open the thread
          </button>
        </div>
      ) : null}
    </div>
  )
}
