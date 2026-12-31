import { FocusView } from "@nessa-ui/react/focus-view"
import { useState } from "react"
import { composerFieldAttribute } from "../../../model/composer-field"
import { AgentAccess } from "../../../simulators/ui/agent-access"
import type { SimulatorsHere } from "../../../simulators/ui/simulators-context"
import { SimulatorView } from "../../../simulators/ui/simulator-view"
import { addComposerImages, addComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { companionNamed, type CompanionRef } from "../../model/companion"
import { draftImageRefusalCopy } from "../panes/composer-images"
import { RemoveFromChat } from "./remove-from-chat"
import { usePlaceBeside } from "./use-place-beside"
import { useRemoveCompanion } from "./use-remove-companion"
import type { ViewFrame } from "./view-frame"

const focusMessage = () =>
  document
    .querySelector<HTMLElement>(
      `[data-companion-view="simulator"] [${composerFieldAttribute}]`,
    )
    ?.focus()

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
  const {
    beside,
    put,
    inTurn,
    remove: takeAway,
  } = usePlaceBeside({
    sessionId,
    companion,
    standing,
  })
  const { refused, remove, onCloseAutoFocus } = useRemoveCompanion({
    sessionId,
    companion,
    onClose: frame.onClose,
    inTurn,
  })
  const [notChanged, setNotChanged] = useState(false)
  return (
    <SimulatorView
      here={here}
      isChatKnown={isChatKnown}
      beside={standing?.at}
      agentUse={standing?.lastUse}
      onBeside={({ phoneId, name }) => put({ at: phoneId, title: name })}
      onTurnedOff={takeAway}
      onPhoto={(photo) => {
        const refusal = dispatch(addComposerImages({ sessionId, files: [photo] }))
        return refusal ? draftImageRefusalCopy(refusal) : "Added to your message"
      }}
      onPointed={(words) => {
        if (dispatch(addComposerQuote({ sessionId, quote: words, comment: "" })))
          return "The message has no room for it"
        requestAnimationFrame(focusMessage)
        return "Added to your message"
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
              {notChanged ? (
                <span
                  className="artifact-toolbar-note chat-companion-refused"
                  role="alert"
                >
                  Couldn’t change it. Try again.
                </span>
              ) : null}
              {standing?.at !== undefined ? (
                <AgentAccess
                  may={beside?.lends ?? "everything"}
                  onChange={(next) => {
                    setNotChanged(false)
                    void put({ lends: next }).then((isPut) => setNotChanged(!isPut))
                  }}
                />
              ) : null}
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
