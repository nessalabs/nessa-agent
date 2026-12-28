import { outputsAt } from "../../application/workspace-state"
import { IconButton } from "../../../ui/icon-button"
import { openArtifact, openView, unpinOutput } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins } from "../../adapters/store/selectors"
import { pinGateway, type OutputPin } from "../../model/output-pins"
import { SidebarRow } from "./sidebar-row"

export function PinnedOutputs() {
  const pins = useWorkspaceSelector(selectOutputPins)
  if (pins.length === 0) return null
  return (
    <div className="workspace-pinned-outputs" role="list" aria-label="Pinned files">
      {pins.map((pin) => (
        <PinnedOutput key={`${pin.sessionId}|${pin.artifactId}`} pin={pin} />
      ))}
    </div>
  )
}

function PinnedOutput({ pin }: { pin: OutputPin }) {
  const dispatch = useWorkspaceDispatch()
  const name = pin.title ?? pin.name
  const key = pinKey(pin)
  const shown = useWorkspaceSelector((state) => {
    const view = state.workspace.chatDetails.view
    if (view?.sessionId !== pin.sessionId) return false
    return view.kind === "outputs"
      ? view.tabs.active === key
      : view.kind === "artifact" && view.artifactId === key
  })
  const gatewayId = pinGateway(pin)
  const isListed = useWorkspaceSelector(
    (state) => outputsAt(state.workspace, pin.sessionId) === gatewayId,
  )
  const title = useWorkspaceSelector((state) =>
    Object.hasOwn(state.workspace.sessions, pin.sessionId)
      ? state.workspace.sessions[pin.sessionId].title
      : null,
  )
  return (
    <div role="listitem" data-pinned-output={key}>
      <SidebarRow
        icon="file"
        label={name}
        title={title ? `${name} · ${title}` : name}
        active={shown}
        current={shown}
        actions={
          <IconButton
            data-pinned-output-unpin=""
            icon="unpin"
            label={`Unpin ${name}`}
            size="sm"
            onClick={(event) => {
              event.stopPropagation()
              dispatch(unpinOutput({ sessionId: pin.sessionId, file: pin }))
            }}
          />
        }
        onClick={() => {
          const { sessionId } = pin
          dispatch(
            isListed
              ? openView({ kind: "outputs", sessionId, file: key })
              : openArtifact({ sessionId, gatewayId, artifactId: key }),
          )
        }}
      />
    </div>
  )
}

export function pinKey(pin: OutputPin): string {
  return pin.artifactId
}
