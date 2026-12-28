import { FocusView } from "@nessa-ui/react/focus-view"
import type { SimulatorsHere } from "../../../simulators/ui/simulators-context"
import { SimulatorView } from "../../../simulators/ui/simulator-view"
import { putCompanion, removeCompanion } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { companionNamed, type CompanionRef } from "../../model/companion"
import { RemoveFromChat } from "./remove-from-chat"
import { useRemoveCompanion } from "./use-remove-companion"
import type { ViewFrame } from "./view-frame"

export function ChatSimulator({
  sessionId,
  companion,
  frame,
  here,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  here: SimulatorsHere
}) {
  const dispatch = useWorkspaceDispatch()
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const isChatKnown = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId) !== undefined,
  )
  const standing = useWorkspaceSelector((state) =>
    companionNamed(selectTranscript(state, sessionId)?.companions, companion),
  )
  const { refused, remove, onCloseAutoFocus } = useRemoveCompanion({
    sessionId,
    companion,
    onClose: frame.onClose,
  })
  return (
    <SimulatorView
      here={here}
      isChatKnown={isChatKnown}
      beside={standing?.at}
      onBeside={async ({ phoneId, name }) => {
        const placed = { ...companion, at: phoneId, title: name }
        const outcome = await dispatch(putCompanion({ sessionId, companion: placed }))
        return outcome === "sent"
      }}
      onTurnedOff={(phoneId) => {
        const off = { ...companion, at: phoneId }
        void dispatch(removeCompanion({ sessionId, companion: off }))
      }}
    >
      {({ toolbar, page }) => (
        <FocusView
          container={frame.container}
          open
          onCloseAutoFocus={onCloseAutoFocus}
          onOpenChange={(next) => {
            if (!next) frame.onClose()
          }}
          title="Simulator"
          description={chat}
          className="artifact-view"
          data-companion-view={companion.view}
          sideChat={frame.sideChat}
          toolbar={
            <div className="artifact-toolbar">
              {toolbar}
              <RemoveFromChat
                standing={standing !== undefined}
                refused={refused}
                onRemove={remove}
              />
            </div>
          }
        >
          {page}
        </FocusView>
      )}
    </SimulatorView>
  )
}
