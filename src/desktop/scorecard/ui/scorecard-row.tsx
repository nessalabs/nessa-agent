import { DesktopIcon } from "../../ui/icons"
import type { Standing } from "../model/scorecard"
import { isOnYou, standingWords } from "../model/words"

export function ScorecardRow({
  standing,
  onOpen,
}: {
  standing: Standing
  onOpen: () => void
}) {
  return (
    <button
      type="button"
      className="chat-context-row chat-context-go"
      data-chat-context-open="scorecard"
      onClick={onOpen}
    >
      <DesktopIcon name="scorecard" size={16} aria-hidden="true" />
      <span className="chat-context-name">Scorecard</span>
      <span className={isOnYou(standing) ? "chat-context-waiting" : "chat-context-trail"}>
        {standingWords(standing).short}
      </span>
      <DesktopIcon
        name="chevronRight"
        size={14}
        className="chat-context-chevron"
        aria-hidden="true"
      />
    </button>
  )
}
