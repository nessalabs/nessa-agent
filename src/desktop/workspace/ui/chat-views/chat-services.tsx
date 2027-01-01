import { useState } from "react"
import { FocusView } from "@nessa-ui/react/focus-view"
import type { ServicesSource } from "../../../services/application/ports"
import { ServicesView } from "../../../services/ui/services-view"
import { addComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { companionNamed, type CompanionRef } from "../../model/companion"
import { quotableEnd } from "../../../../conversation"
import { useOwnFolderHere } from "../use-keys-here"
import { useToolWay } from "../use-tools-here"
import type { ViewFrame } from "./view-frame"

export function ChatServices({
  sessionId,
  companion,
  frame,
  here,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  here: ServicesSource
}) {
  const dispatch = useWorkspaceDispatch()
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const at = useWorkspaceSelector(
    (state) =>
      companionNamed(selectTranscript(state, sessionId)?.companions, companion)?.at,
  )
  const isOn = useToolWay(sessionId, "services") !== "off"
  const isHere = useOwnFolderHere(sessionId)
  const [isFull, setIsFull] = useState(false)
  return (
    <FocusView
      container={frame.container}
      open
      onOpenChange={(next) => {
        if (!next) frame.onClose()
      }}
      title="Services"
      description={chat}
      className="artifact-view"
      data-companion-view={companion.view}
      sideChat={frame.sideChat}
      toolbar={
        <div className="artifact-toolbar">
          <span className="artifact-toolbar-title">Services</span>
          <span className="artifact-toolbar-spacer" />
          {isFull ? (
            <span className="artifact-toolbar-note chat-companion-refused" role="alert">
              The message has no room for the log.
            </span>
          ) : null}
        </div>
      }
    >
      <ServicesView
        source={here}
        sessionId={sessionId}
        at={at}
        looks={isOn && isHere}
        onQuote={(log) => {
          const refusal = dispatch(
            addComposerQuote({ sessionId, quote: quotableEnd(log), comment: "" }),
          )
          setIsFull(refusal !== null)
        }}
      />
    </FocusView>
  )
}
