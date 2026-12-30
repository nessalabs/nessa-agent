import { named, Saying, spoken } from "../../../../conversation"
import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { answerFolderAsk } from "../../adapters/store/linked-folder-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChannel,
  selectGateway,
  selectSession,
} from "../../adapters/store/selectors"
import type { LinkedFolderFailure } from "../../application/ports"
import type { FolderAsk } from "../../model/chat-place"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import { folderName } from "../../model/folder-name"
import { linkedFolderFailureText } from "../linked-folder-failure"
import "./publish-ask-card.css"

export default function FolderQuestion({
  sessionId,
  ask,
}: {
  sessionId: string
  ask: FolderAsk
}) {
  const dispatch = useWorkspaceDispatch()
  const project = useWorkspaceSelector((state) => {
    const channelId = selectSession(state, sessionId)?.channelId
    return channelId === undefined ? undefined : selectChannel(state, channelId)?.name
  })
  const hereName = useWorkspaceSelector(
    (state) => selectGateway(state, LOCAL_GATEWAY_ID)?.label ?? "This Mac",
  )
  const [isSending, setSending] = useState(false)
  const [failure, setFailure] = useState<LinkedFolderFailure | null>(null)
  const title = ["Use ", named(folderName(ask.path)), " on ", named(hereName), "?"]
  const answer = async (allow: boolean) => {
    setSending(true)
    const refused = await dispatch(answerFolderAsk({ askId: ask.askId, allow }))
    setFailure(refused)
    if (refused !== null && refused !== "gone" && refused !== "not-allowed")
      setSending(false)
  }
  return (
    <div
      className="publish-ask"
      role="group"
      aria-label={spoken(title)}
      data-folder-ask={ask.askId}
    >
      <strong className="publish-ask-title">
        <Saying said={title} />
      </strong>
      <div className="publish-ask-facts">
        <span data-folder-ask-path="">
          <Saying said={[named(ask.path)]} />
        </span>
        <span>
          <Saying said={["What for: ", named(ask.why)]} />
        </span>
        <span>
          <Saying
            said={[
              "Every chat in ",
              project === undefined ? "this project" : named(project),
              " can then read and change its files.",
            ]}
          />
        </span>
      </div>
      {failure ? (
        <span role="status">
          {failure === "not-allowed"
            ? "Only someone who can change this project can answer."
            : linkedFolderFailureText[failure]}
        </span>
      ) : null}
      <div className="publish-ask-answers" data-end="">
        <Button
          variant="tinted"
          size="30"
          disabled={isSending}
          onClick={() => void answer(false)}
        >
          Don’t allow
        </Button>
        <Button
          variant="inverse"
          size="30"
          disabled={isSending}
          onClick={() => void answer(true)}
        >
          Allow
        </Button>
      </div>
    </div>
  )
}
