import { useCallback, useMemo } from "react"
import { FolderOpen } from "lucide-react"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from "@nessa-ui/react/dropdown-menu"
import { openView, setArtifactChoices } from "../../adapters/store/commands"
import { useArtifactKey, useMarkOpened } from "./use-artifact"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { artifactPageWidth } from "../../adapters/storage/artifact-preferences"
import { parseQualifiedId } from "../../model/gateway-id"
import type { ArtifactChoices, ChatView } from "../../model/chat-details"
import type { ViewFrame } from "../chat-views/view-frame"
import { DropdownMenuItems } from "../../../ui/menu"
import { useOutputsMenu } from "../chat-views/outputs-menu"
import { ArtifactDocument } from "./artifact-document"
import "./artifacts.css"

type ArtifactViewState = Extract<ChatView, { kind: "artifact" }>

export function ArtifactFocus({
  view,
  frame,
}: {
  view: ArtifactViewState
  frame: ViewFrame
}) {
  const { sessionId, artifactId } = view
  const dispatch = useWorkspaceDispatch()
  const { gatewayId } = parseQualifiedId(sessionId)
  const artifact = useArtifactKey({ gatewayId, artifactId, sessionId })
  useMarkOpened(artifact)
  const published = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.published,
  )
  const file = useMemo(
    () => published?.find((part) => part.artifactId === artifactId),
    [published, artifactId],
  )
  const isListed = useWorkspaceSelector(
    (state) => selectSession(state, sessionId) !== undefined,
  )
  const [width, setWidth] = artifactPageWidth.usePreference()
  const onChoices = useCallback(
    (choices: Partial<ArtifactChoices>) => dispatch(setArtifactChoices(choices)),
    [dispatch],
  )
  const { menu, dialogs } = useOutputsMenu({
    gatewayId,
    sessionId,
    file,
    refresh: isListed,
  })
  return (
    <>
      <ArtifactDocument
        key={`${sessionId}\n${artifactId}`}
        artifact={artifact}
        chat={sessionId}
        file={file}
        choices={view.artifact}
        onChoices={onChoices}
      >
        {({ title, kind, actions, body, leading, note, onEscape }) => (
          <FocusView
            container={frame.container}
            open
            onOpenChange={(next) => {
              if (!next) frame.onClose()
            }}
            onEscapeKeyDown={onEscape}
            title={title}
            className="artifact-view"
            data-artifact-view={artifactId}
            data-artifact-mode={view.artifact.mode}
            data-artifact-width={kind === "document" ? width : undefined}
            menu={
              kind !== "document" && !isListed && !menu ? undefined : (
                <>
                  {kind === "document" ? (
                    <>
                      <DropdownMenuLabel className="artifact-menu-label">
                        Page width
                      </DropdownMenuLabel>
                      <DropdownMenuRadioGroup
                        value={width}
                        onValueChange={(value) =>
                          setWidth(value === "wide" ? "wide" : "standard")
                        }
                      >
                        <DropdownMenuRadioItem
                          value="standard"
                          onSelect={(event) => event.preventDefault()}
                        >
                          Standard
                        </DropdownMenuRadioItem>
                        <DropdownMenuRadioItem
                          value="wide"
                          onSelect={(event) => event.preventDefault()}
                        >
                          Wide
                        </DropdownMenuRadioItem>
                      </DropdownMenuRadioGroup>
                      {isListed || menu ? <DropdownMenuSeparator /> : null}
                    </>
                  ) : null}
                  {isListed ? (
                    <DropdownMenuItem
                      onSelect={() =>
                        void dispatch(
                          openView({
                            kind: "outputs",
                            sessionId,
                            ...(file ? { file: file.artifactId } : {}),
                          }),
                        )
                      }
                    >
                      <FolderOpen />
                      Show in Outputs
                    </DropdownMenuItem>
                  ) : null}
                  <DropdownMenuItems>{menu}</DropdownMenuItems>
                </>
              )
            }
            sideChat={frame.sideChat}
            toolbar={
              <div className="artifact-toolbar">
                <span className="artifact-toolbar-name">
                  {leading}
                  <span className="artifact-toolbar-title" aria-hidden="true">
                    {title}
                  </span>
                </span>
                <span className="artifact-toolbar-spacer" />
                {note}
                {actions}
              </div>
            }
          >
            {body}
          </FocusView>
        )}
      </ArtifactDocument>
      {dialogs}
    </>
  )
}
