import { useId, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { cloudProvider } from "../../../clouds/model/clouds"
import { openCloudBoxes } from "../../../settings"
import { DesktopIcon } from "../../../ui/icons"
import {
  chatHeadsFor,
  headsFor,
  chatMoveOf,
  moveChat,
  retryChatMove,
} from "../../adapters/store/chat-move-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChatPlace,
  selectCloudOf,
  selectGateway,
} from "../../adapters/store/selectors"
import type { ChatPlace } from "../../model/chat-place"
import { LOCAL_GATEWAY_ID } from "../../model/gateway-id"
import {
  placeFailureWords,
  shortStepWords,
  type Place,
  type PlaceSwitch,
} from "../../model/project-place"

export function doingWords(
  move: PlaceSwitch,
  place: ChatPlace | undefined,
): string | undefined {
  if (move.phase === "moving") return shortStepWords[move.step]
  const target = move.phase === "committing" ? move.target : undefined
  if (target === "cloud" || (!target && place?.work === "going")) return "Moving there…"
  if (target === "here" || place?.work === "returning") return "Coming back…"
  return undefined
}

function hasFailed(
  move: PlaceSwitch,
  place: ChatPlace | undefined,
): move is Extract<PlaceSwitch, { phase: "failed" }> {
  return move.phase === "failed" && move.target !== headsFor(place)
}

export function moveNote(
  move: PlaceSwitch,
  place: ChatPlace | undefined,
): string | undefined {
  if (hasFailed(move, place)) {
    const cloud = move.cloud && cloudProvider(move.cloud).name
    return move.said ?? placeFailureWords(move.cause, cloud)
  }
  if (move.phase === "moving" || move.phase === "committing") return undefined
  return place?.trouble ?? place?.told ?? undefined
}

export function ChatPlaceRow({
  sessionId,
  folder,
}: {
  sessionId: string
  folder: string | undefined
}) {
  const dispatch = useWorkspaceDispatch()
  const list = useId()
  const [isOpen, setOpen] = useState(false)
  const place = useWorkspaceSelector((state) => selectChatPlace(state, sessionId))
  const move = useWorkspaceSelector((state) => chatMoveOf(state.workspace, sessionId))
  const heads = useWorkspaceSelector((state) => chatHeadsFor(state.workspace, sessionId))
  const cloud = useWorkspaceSelector((state) => selectCloudOf(state, sessionId))
  const hereName = useWorkspaceSelector(
    (state) => selectGateway(state, LOCAL_GATEWAY_ID)?.label ?? "This Mac",
  )
  const target =
    move.phase === "moving" || move.phase === "committing" ? move.target : heads
  const known = ("cloud" in move && move.cloud) || cloud
  const cloudName = known ? cloudProvider(known).name : "Cloud"
  const doing = doingWords(move, place)
  const runsOn = target === "cloud" ? cloudName : hereName
  const note = moveNote(move, place)
  const choices = [
    {
      to: "here",
      icon: "device",
      name: hereName,
      detail:
        place && place.work !== "here"
          ? "Back to its folder here"
          : (folder ?? "Where it began"),
    },
    {
      to: "cloud",
      icon: "cloudDevice",
      name: cloudName,
      detail: "With its own copy of the folder",
    },
  ] as const
  const choose = (to: Place) => {
    setOpen(false)
    dispatch(moveChat({ sessionId, to }))
  }
  return (
    <div className="chat-place" data-chat-place={target} data-chat-place-doing={doing}>
      <button
        type="button"
        className="chat-context-row chat-context-go"
        aria-expanded={isOpen}
        aria-controls={list}
        data-chat-place-open=""
        onClick={() => setOpen(!isOpen)}
      >
        <DesktopIcon
          name={target === "cloud" ? "cloudDevice" : "device"}
          size={16}
          aria-hidden="true"
        />
        <span className="chat-context-name">{runsOn}</span>
        {doing ? <span className="chat-context-trail">{doing}</span> : null}
        <DesktopIcon
          name="chevronRight"
          size={14}
          className="chat-context-chevron"
          aria-hidden="true"
        />
      </button>
      {isOpen ? (
        <div
          id={list}
          role="group"
          aria-label="Where it runs"
          className="chat-place-choices"
        >
          {choices.map(({ to, icon, name, detail }) => (
            <button
              key={to}
              type="button"
              aria-pressed={target === to}
              className="chat-context-row chat-context-go"
              data-chat-place-choice={to}
              disabled={to === "cloud" && place?.work === "returning"}
              onClick={() => choose(to)}
            >
              <DesktopIcon name={icon} size={16} aria-hidden="true" />
              <span className="chat-place-choice">
                <span>{name}</span>
                {detail ? <small title={detail}>{detail}</small> : null}
              </span>
              {target === to ? (
                <DesktopIcon name="check" size={14} aria-hidden="true" />
              ) : null}
            </button>
          ))}
        </div>
      ) : null}
      <span className="sr-only" role="status">
        {doing ?? `Runs on ${runsOn}`}
      </span>
      <p className="chat-place-note" role="status" data-chat-place-note="">
        {note ? <span>{note}</span> : null}
        {hasFailed(move, place) && move.boxMayBeLeft ? (
          <Button variant="plain" size="28" onClick={openCloudBoxes}>
            See boxes
          </Button>
        ) : null}
        {hasFailed(move, place) ? (
          <Button
            variant="plain"
            size="28"
            onClick={() => dispatch(retryChatMove(sessionId))}
          >
            Try again
          </Button>
        ) : null}
      </p>
    </div>
  )
}
