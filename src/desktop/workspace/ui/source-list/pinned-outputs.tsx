import { IconButton } from "../../../ui/icon-button"
import { openView, unpinOutput } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectOutputPins, selectTranscript } from "../../adapters/store/selectors"
import { samePin, type OutputPin } from "../../model/output-pins"
import type { FilePart } from "../../model/transcript"
import { publishedKeys } from "../chrome/chat-context"
import { SidebarRow } from "./sidebar-row"

export function PinnedOutputs() {
  const pins = useWorkspaceSelector(selectOutputPins)
  if (pins.length === 0) return null
  return (
    <div className="workspace-pinned-outputs" role="list" aria-label="Pinned files">
      {pins.map((pin) => (
        <PinnedOutput key={`${pin.sessionId}|${pin.digest}|${pin.name}`} pin={pin} />
      ))}
    </div>
  )
}

function PinnedOutput({ pin }: { pin: OutputPin }) {
  const dispatch = useWorkspaceDispatch()
  const published = useWorkspaceSelector(
    (state) => selectTranscript(state, pin.sessionId)?.published,
  )
  const key = pinKey(pin, published)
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
          dispatch(openView({ kind: "outputs", sessionId: pin.sessionId, file: key }))
        }
      />
    </div>
  )
}

export function pinKey(
  pin: OutputPin,
  published: readonly Pick<FilePart, "name" | "digest">[] | undefined,
): string {
  const listed = publishedKeys(published ?? []).find(({ file }) =>
    samePin(pin, pin.sessionId, file),
  )
  return (listed ?? publishedKeys([pin])[0]).key
}
