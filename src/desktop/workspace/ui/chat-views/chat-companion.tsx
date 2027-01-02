import { useContext, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FocusView } from "@nessa-ui/react/focus-view"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import {
  companionNamed,
  isDatabase,
  isKeys,
  isRequests,
  isServices,
  simulatorView,
  toolOf,
  type CompanionRef,
} from "../../model/companion"
import { DatabasesContext } from "../../../databases/ui/databases-context"
import { RequestsContext } from "../../../requests/ui/requests-context"
import { ServicesContext } from "../../../services/ui/services-context"
import { SecretsContext } from "../../../secrets"
import { SimulatorsContext } from "../../../simulators/ui/simulators-context"
import { useAppContent } from "../app-content"
import { sharedHere } from "../share-people"
import { useToolsOfChat } from "../use-tools-here"
import { toolLooks } from "../../../tools/model/tools"
import { useToolsAt } from "../../../tools/ui/tools-context"
import { useKeysHere, useOwnFolderHere } from "../use-keys-here"
import { ChatDatabase } from "./chat-database"
import { ChatKeys } from "./chat-keys"
import { ChatRequests } from "./chat-requests"
import { ChatServices } from "./chat-services"
import { ChatSimulator } from "./chat-simulator"
import "../artifacts/artifacts.css"
import "./chat-companion.css"
import { RemoveFromChat } from "./remove-from-chat"
import { useRemoveCompanion } from "./use-remove-companion"
import type { ViewFrame } from "./view-frame"

export function ChatCompanion(props: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
}) {
  const simulators = useContext(SimulatorsContext)
  const services = useContext(ServicesContext)
  const secrets = useContext(SecretsContext)
  const keysHere = useKeysHere(props.sessionId)
  const databases = useContext(DatabasesContext)
  const requests = useContext(RequestsContext)
  const isHere = useOwnFolderHere(props.sessionId)
  const { appId, view } = props.companion
  const tool = toolOf(props.companion)
  const ways = useToolsAt(useToolsOfChat(props.sessionId))?.effective
  if (tool && (ways?.[tool] ?? "off") === "off")
    return <CompanionPage {...props} turnedOff={toolLooks[tool].name} />
  if (databases && isHere && isDatabase(props.companion))
    return <ChatDatabase {...props} here={databases.source} />
  if (requests && isHere && isRequests(props.companion))
    return <ChatRequests key={props.sessionId} {...props} here={requests} />
  if (secrets && keysHere && isKeys(props.companion))
    return <ChatKeys {...props} here={secrets} />
  if (services && isServices(props.companion))
    return <ChatServices {...props} here={services} />
  return simulators && appId === null && view === simulatorView ? (
    <ChatSimulator {...props} here={simulators} />
  ) : (
    <CompanionPage {...props} />
  )
}

function CompanionPage({
  sessionId,
  companion,
  frame,
  turnedOff,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
  turnedOff?: string
}) {
  const content = useAppContent()
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const standing = useWorkspaceSelector((state) =>
    companionNamed(selectTranscript(state, sessionId)?.companions, companion),
  )
  const [last, setLast] = useState(standing)
  if (standing && standing !== last) setLast(standing)
  const title = turnedOff ?? standing?.title ?? last?.title ?? "Closed"
  const { refused, remove, onCloseAutoFocus } = useRemoveCompanion({
    sessionId,
    companion,
    onClose: frame.onClose,
  })
  return (
    <FocusView
      container={frame.container}
      open
      onCloseAutoFocus={onCloseAutoFocus}
      onOpenChange={(next) => {
        if (!next) frame.onClose()
      }}
      title={title}
      description={chat}
      className="artifact-view"
      data-companion-view={companion.view}
      sideChat={frame.sideChat}
      toolbar={
        <div className="artifact-toolbar">
          <span className="artifact-toolbar-title">{title}</span>
          {standing?.status ? (
            <span className="artifact-toolbar-note chat-companion-status" role="status">
              {standing.status}
            </span>
          ) : null}
          <span className="artifact-toolbar-spacer" />
          <RemoveFromChat
            standing={standing !== undefined && !turnedOff}
            refused={refused}
            onRemove={remove}
          />
        </div>
      }
    >
      {standing && companion.appId !== null ? (
        <div className="chat-companion-page">
          {content?.({
            appId: companion.appId,
            view: companion.view,
            place: "focus",
            at: standing.at,
            sessionId: sharedHere(sessionId),
            onOpened: frame.onClose,
          })}
        </div>
      ) : (
        <div className="chat-companion-page chat-companion-closed" role="status">
          <EmptyState
            title={standing && !turnedOff ? `Can’t show ${title}` : `${title} was closed`}
            description={
              standing && !turnedOff
                ? "Update Nessa to open it here."
                : "It’s no longer beside this chat."
            }
            action={
              <Button type="button" variant="tinted" size="sm" onClick={frame.onClose}>
                Back to the chat
              </Button>
            }
          />
        </div>
      )}
    </FocusView>
  )
}
