import { chatNamed, outputsAt } from "../../application/workspace-state"
import type {
  ArtifactChanges,
  ArtifactDrafts,
  ArtifactSource,
} from "../../application/ports"
import type { LiveDocs } from "../../../live-docs"
import type { SandboxOrigin } from "../../../widgets/app/application/ports"
import type { ArtifactChoices } from "../../model/chat-details"
import type { WorkspaceCommand } from "./commands"
import { workspaceActions } from "./slice"

export interface ArtifactPorts {
  readonly source: ArtifactSource | undefined
  readonly changes: ArtifactChanges | undefined
  readonly drafts: ArtifactDrafts | undefined
  readonly liveDocs: LiveDocs | undefined
  readonly sandbox: SandboxOrigin | undefined
  readonly newId: () => string
}

export function artifactPorts(): WorkspaceCommand<ArtifactPorts> {
  return (
    _dispatch,
    _getState,
    { artifacts, artifactChanges, artifactDrafts, liveDocs, pageSandbox, newId },
  ) => ({
    source: artifacts,
    changes: artifactChanges,
    drafts: artifactDrafts,
    liveDocs,
    sandbox: pageSandbox,
    newId,
  })
}

export function openArtifact({
  sessionId: givenId,
  gatewayId: heldAt,
  artifactId,
  choices,
}: {
  sessionId: string
  gatewayId?: string
  artifactId: string
  choices?: Partial<ArtifactChoices>
}): WorkspaceCommand {
  return (dispatch, getState) => {
    const state = getState().workspace
    const sessionId = chatNamed(state, givenId)
    const gatewayId = heldAt ?? outputsAt(state, sessionId)
    const { view } = state.chatDetails
    if (
      view?.kind === "artifact" &&
      view.sessionId === sessionId &&
      view.gatewayId === gatewayId &&
      view.artifactId === artifactId
    ) {
      if (choices) dispatch(workspaceActions.artifactChoicesSet(choices))
      return
    }
    dispatch(
      workspaceActions.openView({
        kind: "artifact",
        sessionId,
        gatewayId,
        artifactId,
        ...(choices ? { choices } : {}),
      }),
    )
  }
}
