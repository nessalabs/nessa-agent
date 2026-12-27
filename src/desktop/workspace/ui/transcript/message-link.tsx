import { chatAddress, type TurnPlace } from "../../../model/chat-address"
import { IconButton } from "../../../ui/icon-button"
import { copyIcon, useCopy } from "../../../ui/use-copy"
import { parseQualifiedId } from "../../model/gateway-id"
import "./message-link.css"

export function MessageLink({
  sessionId,
  place,
}: {
  sessionId: string
  place: TurnPlace
}) {
  const copying = useCopy(chatAddress(parseQualifiedId(sessionId).rawId, place))
  if (!copying) return null
  const { said, copy } = copying
  return (
    <span className="workspace-message-link" data-said={said}>
      <IconButton
        icon={copyIcon(said)}
        label={
          said === "copied"
            ? "Copied"
            : said === "refused"
              ? "Couldn’t Copy"
              : "Copy Link to Message"
        }
        size="sm"
        data-copy-message-link=""
        onClick={copy}
      />
      <span className="sr-only" role="status">
        {said === "copied" ? "Link copied" : said === "refused" ? "Couldn’t copy" : ""}
      </span>
    </span>
  )
}
