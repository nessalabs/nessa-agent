import { IconButton } from "../../../ui/icon-button"
import { openView, unpinOutput } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins } from "../../adapters/store/selectors"
import type { OutputPin } from "../../model/output-pins"
import { SidebarRow } from "./sidebar-row"

export function PinnedOutputs() {
  const pins = useWorkspaceSelector(selectOutputPins)
  const view = useWorkspaceSelector((state) => state.workspace.chatDetails.view)
  if (pins.length === 0) return null
  return (
    <div className="workspace-pinned-outputs" role="list" aria-label="Pinned files">
      {pins.map((pin) => {
        const key = pinKey(pin)
        const shown =
          view?.kind === "outputs" &&
          view.sessionId === pin.sessionId &&
          view.tabs.active === key
        return <PinnedOutput key={`${pin.sessionId}|${key}`} pin={pin} shown={shown} />
      })}
    </div>
  )
}

function PinnedOutput({ pin, shown }: { pin: OutputPin; shown: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const title = useWorkspaceSelector((state) =>
    Object.hasOwn(state.workspace.sessions, pin.sessionId)
      ? state.workspace.sessions[pin.sessionId].title
      : null,
  )
  return (
    <div role="listitem" data-pinned-output={pinKey(pin)}>
      <SidebarRow
        icon="file"
        label={pin.name}
        title={title ? `${pin.name} · ${title}` : pin.name}
        active={shown}
        current={shown}
        actions={
          <IconButton
            data-pinned-output-unpin=""
            icon="unpin"
            label={`Unpin ${pin.name}`}
            size="sm"
            onClick={(event) => {
              event.stopPropagation()
              dispatch(unpinOutput({ sessionId: pin.sessionId, file: pin }))
            }}
          />
        }
        onClick={() =>
          dispatch(
            openView({ kind: "outputs", sessionId: pin.sessionId, file: pinKey(pin) }),
          )
        }
      />
    </div>
  )
}

function pinKey(pin: OutputPin): string {
  return `${pin.digest}:${pin.name}:0`
}
