import type { ArtifactDrafts, ArtifactSource } from "../../application/ports"
import type { SandboxOrigin } from "../../../widgets/app/application/ports"
import type { ArtifactChoices } from "../../model/chat-details"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export interface ArtifactPorts {
  readonly source: ArtifactSource | undefined
  readonly drafts: ArtifactDrafts | undefined
  readonly sandbox: SandboxOrigin | undefined
  readonly newId: () => string
}

export function artifactPorts(): WorkspaceCommand<ArtifactPorts> {
  return (_dispatch, _getState, { artifacts, artifactDrafts, pageSandbox, newId }) => ({
    source: artifacts,
    drafts: artifactDrafts,
    sandbox: pageSandbox,
    newId,
  })
}

export function openArtifact({
  sessionId,
  artifactId,
  choices,
}: {
  sessionId: string
  artifactId: string
  choices?: Partial<ArtifactChoices>
}): WorkspaceCommand {
  return (dispatch, getState) => {
    const view = getState().workspace.chatDetails.view
    if (
      view?.kind === "artifact" &&
      view.sessionId === sessionId &&
      view.artifactId === artifactId
    ) {
      if (choices) dispatch(workspaceActions.artifactChoicesSet(choices))
      return
    }
    dispatch(
      workspaceActions.openView({
        kind: "artifact",
        sessionId,
        artifactId,
        ...(choices ? { choices } : {}),
      }),
    )
  }
}
