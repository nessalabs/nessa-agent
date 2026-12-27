import { conversationLeasePlace, conversationLeaseStatus } from "@nessa/client/internal"
import type { RefObject } from "react"
import type { TranscriptLease } from "../../model/transcript"
import { isDefaultChannel } from "../../application/workspace-state"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { useRememberedSession } from "../../adapters/store/remembered-session"
import { revealSession } from "../../adapters/store/commands"
import { useListedChannel, useWorkspaceFrame } from "../workspace-frame"
import { tooltip } from "../../../ui/tooltip"
export function placeNote(lease: TranscriptLease | undefined): string | undefined {
  if (!lease || lease.state === "unreadable" || lease.environment === undefined)
    return undefined
  return conversationLeasePlace(lease)
}

export function leaseNote(lease: TranscriptLease): string | undefined {
  if (lease.state === "unreadable") return undefined
  return conversationLeaseStatus(lease)
}

export function TranscriptHeading({
  sessionId,
  titleRef,
  lease,
  hidden = false,
}: {
  sessionId: string
  titleRef: RefObject<HTMLHeadingElement | null>
  lease?: TranscriptLease
  hidden?: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const frame = useWorkspaceFrame()
  const session = useRememberedSession(sessionId)
  const channel = useWorkspaceSelector((state) =>
    session ? selectChannel(state, session.channelId) : undefined,
  )
  const listed = useListedChannel()
  if (!session) return null
  const showChannel =
    channel !== undefined && channel.id !== listed && !isDefaultChannel(channel.id)
  const where = lease?.environment
  const place = where === undefined || where === "here" ? undefined : placeNote(lease)
  const note = lease && lease.state !== "live" ? leaseNote(lease) : undefined
  const said = [
    showChannel ? (
      <button
        key="channel"
        type="button"
        className="workspace-heading-channel"
        {...tooltip("Show in Sidebar")}
        onClick={() => {
          dispatch(revealSession({ sessionId }))
          frame.showRow(sessionId)
        }}
      >
        {channel.name}
      </button>
    ) : null,
    place ? (
      <span key="place" data-workspace-place={where}>
        {place}
      </span>
    ) : null,
    note ? <span key="note">{note}</span> : null,
  ].filter((each) => each !== null)
  return (
    <div className="workspace-heading" hidden={hidden}>
      <h2 ref={titleRef}>{session.title}</h2>
      {said.length > 0 ? (
        <p>
          {said.flatMap((each, index) =>
            index === 0
              ? [each]
              : [
                  <span key={`dot-${index}`} aria-hidden="true">
                    {" · "}
                  </span>,
                  each,
                ],
          )}
        </p>
      ) : null}
    </div>
  )
}
