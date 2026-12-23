import { IconButton } from "../../../ui/icon-button"
import { openView, unpinOutput } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins } from "../../adapters/store/selectors"
import type { OutputPin } from "../../model/output-pins"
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
    return (
      view?.kind === "outputs" &&
      view.sessionId === pin.sessionId &&
      view.tabs.active === key
    )
  })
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
          dispatch(openView({ kind: "outputs", sessionId: pin.sessionId, file: key }))
        }}
      />
    </div>
  )
}

export function pinKey(pin: OutputPin): string {
  return pin.artifactId
}
