import { OwnerMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import { hereId, useSidebarView, useWorkspaceDispatch } from "../../workspace"
import { openSession } from "../../workspace/adapters/store/commands"
import { qualifyEntityId } from "../../workspace/model/gateway-id"
import { reachedGatewayId } from "../application/reached-gateways"
import {
  reachedMore,
  reachedReading,
  reachedWork,
  type ReachedWork,
} from "../model/reached"
import { accessLabels, receivedWork, subjectName, type Share } from "../model/shares"
import { SharedIssue } from "./shared-issue"
import { SharedProject } from "./shared-project"
import { useReachedShares, useReceivedShares, useShareCandidates } from "./shares-context"
import "./shares.css"

/**
 * Shared with you's page: the list, or a shared issue or project open in it.
 * A shared chat opens in the workspace's own chat view, as the person's
 * chats do.
 */
export function SharedWithYouPage() {
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const { read } = useReceivedShares()
  const open = sidebar?.state.shared ?? null
  const shares = read.kind === "read" ? read.value : undefined
  const close = () => sidebar?.dispatch({ type: "showShared", open: null })
  const openChat = (conversationId: string, gatewayId?: string) => {
    const sessionId =
      gatewayId === undefined
        ? hereId(conversationId)
        : qualifyEntityId(gatewayId, conversationId)
    dispatch(openSession({ sessionId }))
    sidebar?.dispatch({ type: "workspaceMoved" })
  }
  const share = open
    ? shares?.shares.find(
        (each) => each.work.kind === open.kind && each.work.id === open.id,
      )
    : undefined
  if (open?.kind === "issue")
    return <SharedIssue issueId={open.id} share={share} onClose={close} />
  if (open?.kind === "channel")
    return (
      <SharedProject
        key={open.id}
        channelId={open.id}
        share={share}
        onOpenChat={(conversationId) => openChat(conversationId)}
        onClose={close}
      />
    )
  return (
    <SharedList
      onOpen={(target) => {
        if (target.kind === "conversation") openChat(target.id, target.gatewayId)
        else
          sidebar?.dispatch({
            type: "showShared",
            open: { kind: target.kind, id: target.id },
          })
      }}
    />
  )
}

/** What a row opens: a shared chat, issue or project. */
interface OpenTarget {
  readonly kind: "conversation" | "issue" | "channel"
  readonly id: string
  /** The id of the reach of another person's gateway it is on, when it is not on the window's own. */
  readonly gatewayId?: string
}

function SharedList({ onOpen }: { onOpen: (target: OpenTarget) => void }) {
  const { read, showMore } = useReceivedShares()
  const candidates = useShareCandidates()
  const known = candidates.kind === "read" ? candidates.value : undefined
  const rows = read.kind === "read" ? receivedWork(read.value) : []
  const reachedNow = useReachedShares()
  const reached = reachedWork(reachedNow)
  const more =
    (read.kind === "read" && read.value.more === true) || reachedMore(reachedNow)
  return (
    <div className="shared-page" data-shared-with-you>
      <h1 className="shared-title">Shared with you</h1>
      {read.kind === "read" &&
      rows.length === 0 &&
      reached.length === 0 &&
      !more &&
      !reachedReading(reachedNow) ? (
        <p className="shared-empty">Nothing is shared with you now.</p>
      ) : null}
      <ul role="list" className="shared-list">
        {rows.map((share) => (
          <li key={`${share.work.kind}:${share.work.id}`}>
            <SharedRow
              share={share}
              ownerName={ownerName(share, known)}
              onOpen={onOpen}
            />
          </li>
        ))}
        {reached.map((each) => (
          <li key={`${each.gatewayKey}:${each.share.work.id}`}>
            <ReachedRow
              reached={each}
              ownerName={offeredBy(each.from, known)}
              onOpen={onOpen}
            />
          </li>
        ))}
      </ul>
      {more ? (
        <button
          type="button"
          className="teams-text-button shared-more"
          data-shared-more
          onClick={showMore}
        >
          Show more
        </button>
      ) : null}
    </div>
  )
}

const untitled = {
  issue: "Untitled issue",
  conversation: "Untitled chat",
  channel: "Untitled project",
} as const

/** Who offered a reached gateway, by the organization's people the window knows. */
function offeredBy(
  from: string | undefined,
  known: Parameters<typeof subjectName>[1],
): string {
  return known?.people.find((person) => person.id === from)?.name ?? "Someone"
}

function ownerName(share: Share, known: Parameters<typeof subjectName>[1]): string {
  return share.owner ? subjectName(share.owner, known) : "Someone"
}

function SharedRow({
  share,
  ownerName: owner,
  onOpen,
}: {
  share: Share
  ownerName: string
  onOpen: (target: OpenTarget) => void
}) {
  return (
    <button
      type="button"
      className="shared-row"
      data-shared-row={`${share.work.kind}:${share.work.id}`}
      onClick={() => onOpen(share.work)}
    >
      <span className="shared-row-icon" aria-hidden="true">
        {share.work.kind === "conversation" && share.owner ? (
          <OwnerMark owner={share.owner} name={owner} />
        ) : (
          <DesktopIcon name={share.work.kind === "issue" ? "tag" : "folder"} />
        )}
      </span>
      <span className="teams-row-text">
        <span className="teams-row-name">{share.title ?? untitled[share.work.kind]}</span>
        <span className="teams-row-detail">
          {owner} · {accessLabels[share.access]}
        </span>
      </span>
    </button>
  )
}

/** A chat shared from another person's own gateway: named by that gateway, and whether it is away. */
function ReachedRow({
  reached: { gatewayKey, route, title, from, away, share },
  ownerName,
  onOpen,
}: {
  reached: ReachedWork
  ownerName: string
  onOpen: (target: OpenTarget) => void
}) {
  return (
    <button
      type="button"
      className="shared-row"
      data-shared-row={`${share.work.kind}:${share.work.id}`}
      data-shared-gateway={gatewayKey}
      data-shared-away={away || undefined}
      onClick={() =>
        onOpen({ ...share.work, gatewayId: reachedGatewayId(gatewayKey, route) })
      }
    >
      <span className="shared-row-icon" aria-hidden="true">
        {from === undefined ? null : (
          <OwnerMark owner={{ kind: "person", id: from }} name={ownerName} />
        )}
      </span>
      <span className="teams-row-text">
        <span className="teams-row-name">{share.title ?? untitled.conversation}</span>
        <span className="teams-row-detail">
          {title} · {accessLabels[share.access]}
          {away ? " · Away" : null}
        </span>
      </span>
    </button>
  )
}

export default SharedWithYouPage
