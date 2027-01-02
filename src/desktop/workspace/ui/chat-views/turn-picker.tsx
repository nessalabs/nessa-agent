import { DiffCounts } from "@nessa-ui/react/diff-file"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../../ui/menu"
import { setChangesTurn } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectTranscript } from "../../adapters/store/selectors"
import { isUnknown, type ChangedTurn } from "../../model/changed-turns"
import { messageAt } from "../../model/message-turn"
import { messageText, type Message } from "../../model/transcript"
import "./turn-picker.css"

const wholeChat = ""
const noMessages: readonly Message[] = []

export function TurnPicker({
  sessionId,
  turnId,
  turns,
}: {
  sessionId: string
  turnId: string | null
  turns: readonly ChangedTurn[]
}) {
  const dispatch = useWorkspaceDispatch()
  const messages = useWorkspaceSelector(
    (state) => selectTranscript(state, sessionId)?.messages ?? noMessages,
  )
  const latest = turns.at(-1)?.turnId
  const asked = (of: string) => {
    const message = messageAt(messages, { turnId: of, reply: false })
    return (message?.role === "user" && messageText(message).trim()) || "Earlier turn"
  }
  const chosen =
    turnId === null
      ? "All of this chat"
      : turnId === latest
        ? "Latest turn"
        : asked(turnId)
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="tinted" size="30" className="turn-picker" data-turn-picker="">
          <span>{chosen}</span>
          <DesktopIcon name="chevronDown" size={14} aria-hidden="true" />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="turn-picker-menu">
        <MenuRadioGroup
          value={turnId ?? wholeChat}
          onValueChange={(next) =>
            dispatch(setChangesTurn({ turnId: next === wholeChat ? null : next }))
          }
        >
          {[...turns].reverse().map((turn) => (
            <MenuRadioItem key={turn.turnId} value={turn.turnId}>
              <span className="turn-picker-name">{asked(turn.turnId)}</span>
              <TurnValue turn={turn} />
            </MenuRadioItem>
          ))}
          <MenuRadioItem value={wholeChat}>
            <span className="turn-picker-name">All of this chat</span>
          </MenuRadioItem>
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

function TurnValue({ turn }: { turn: ChangedTurn }) {
  const { changed } = turn
  if (changed && changed.files > 0)
    return <DiffCounts additions={changed.additions} deletions={changed.deletions} />
  return (
    <span className="turn-picker-none">
      {isUnknown(turn) ? "Not tracked" : "No changes"}
    </span>
  )
}
