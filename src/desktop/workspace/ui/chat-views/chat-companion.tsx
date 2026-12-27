import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FocusView } from "@nessa-ui/react/focus-view"
import { IconButton } from "../../../ui/icon-button"
import { removeCompanion } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectTranscript } from "../../adapters/store/selectors"
import { companionNamed, type CompanionRef } from "../../model/companion"
import { useAppContent } from "../app-content"
import { sharedHere } from "../share-people"
import "../artifacts/artifacts.css"
import "./chat-companion.css"
import { useReturnFocus } from "./return-focus"
import type { ViewFrame } from "./view-frame"

export function ChatCompanion({
  sessionId,
  companion,
  frame,
}: {
  sessionId: string
  companion: CompanionRef
  frame: ViewFrame
}) {
  const dispatch = useWorkspaceDispatch()
  const content = useAppContent()
  const chat = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const standing = useWorkspaceSelector((state) =>
    companionNamed(selectTranscript(state, sessionId)?.companions, companion),
  )
  const [last, setLast] = useState(standing)
  if (standing && standing !== last) setLast(standing)
  const title = standing?.title ?? last?.title ?? "Closed"
  const [refused, setRefused] = useState(false)
  const open = useRef(true)
  useEffect(() => {
    open.current = true
    return () => {
      open.current = false
    }
  }, [])
  const removed = useRef(false)
  const onCloseAutoFocus = useReturnFocus(useCallback(() => removed.current, []))
  const remove = () => {
    setRefused(false)
    void dispatch(removeCompanion({ sessionId, companion })).then((outcome) => {
      if (!open.current) return
      if (outcome !== "sent") return setRefused(true)
      removed.current = true
      frame.onClose()
    })
  }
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
          {refused ? (
            <span className="artifact-toolbar-note chat-companion-refused" role="alert">
              Couldn’t remove it. Try again.
            </span>
          ) : null}
          {standing ? (
            <IconButton
              icon="delete"
              label="Remove from chat"
              className="artifact-action"
              onClick={remove}
            />
          ) : null}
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
            title={standing ? `Can’t show ${title}` : `${title} was closed`}
            description={
              standing
                ? "Update Nessa to open it here."
                : "It’s no longer beside this chat."
            }
            action={
              <Button type="button" variant="outline" size="sm" onClick={frame.onClose}>
                Back to the chat
              </Button>
            }
          />
        </div>
      )}
    </FocusView>
  )
}
