import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { QuietNote } from "../../../ui/quiet-note"
import { askOrEnd } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useRememberedValue } from "../../adapters/store/remembered-session"
import { selectHandover, selectHandoverSaid } from "../../adapters/store/selectors"
import { noteOn, standing, wishFor } from "../../model/handover"
import "./handover-bar.css"

function useHandover(sessionId: string) {
  const live = useWorkspaceSelector((state) => selectHandover(state, sessionId))
  const said = useWorkspaceSelector((state) => selectHandoverSaid(state, sessionId))
  const handover = useRememberedValue(sessionId, live)
  return { handover, note: handover && noteOn(handover, said) }
}

export function HandoverBar({ sessionId }: { sessionId: string }) {
  const dispatch = useWorkspaceDispatch()
  const { handover, note } = useHandover(sessionId)
  if (!handover) return null
  const wish = wishFor(handover)
  return (
    <div className="handover-bar" data-handover-bar={handover.stage}>
      <RandomAvatar
        className="handover-person"
        seed={handover.username}
        name={handover.username}
      />
      <div className="handover-words" role="status">
        <p className="handover-standing">{standing(handover)}</p>
        {note ? <p className="handover-note">{note}</p> : null}
      </div>
      {wish ? (
        <Button
          variant="tinted"
          size="28"
          data-handover-wish={wish}
          onClick={() => dispatch(askOrEnd({ sessionId, wish }))}
        >
          {wish === "cancel" ? "Cancel" : "Take Back"}
        </Button>
      ) : null}
    </div>
  )
}

export function HandoverNote({ sessionId }: { sessionId: string }) {
  const { note } = useHandover(sessionId)
  return note ? <QuietNote data-handover-note>{note}</QuietNote> : null
}
