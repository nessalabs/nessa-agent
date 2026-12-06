import { OwnerMark } from "../../teams"
import { DesktopIcon } from "../../ui/icons"
import { useSidebarView, useWorkspaceDispatch } from "../../workspace"
import { openSession } from "../../workspace/adapters/store/commands"
import { LOCAL_GATEWAY_ID, qualifyEntityId } from "../../workspace/model/gateway-id"
import { reachedGatewayId } from "../application/reached-gateways"
import { reachedMore, reachedReading, reachedWork } from "../model/reached"
import {
  accessLabels,
  personSubject,
  receivedWork,
  subjectName,
  type Share,
} from "../model/shares"
import { SharedIssue } from "./shared-issue"
import { SharedProject } from "./shared-project"
import {
  useReachedShares,
  useReceivedShares,
  useSharedPlace,
  useShareCandidates,
} from "./shares-context"
import "./shares.css"

/**
 * Shared with you's page: the list, or a shared issue or project open in it.
 * A shared chat opens in the workspace's own chat view, as the person's
 * chats do.
 */
export function SharedWithYouPage() {
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const open = sidebar?.state.shared ?? null
  const place = useSharedPlace(open?.gatewayId)
  const shares = place.read.kind === "read" ? place.read.value : undefined
  const close = () => sidebar?.dispatch({ type: "showShared", open: null })
  const openSessionId = (sessionId: string) => {
    dispatch(openSession({ sessionId }))
    sidebar?.dispatch({ type: "workspaceMoved" })
  }
  const share = open
    ? shares?.shares.find(
        (each) => each.work.kind === open.kind && each.work.id === open.id,
      )
    : undefined
  if (open?.kind === "issue")
    return (
      <SharedIssue
        key={`${open.gatewayId ?? ""} ${open.id}`}
        issueId={open.id}
        gatewayId={open.gatewayId}
        share={share}
        onOpenChat={openSessionId}
        onClose={close}
      />
    )
  if (open?.kind === "channel")
    return (
      <SharedProject
        key={`${open.gatewayId ?? ""} ${open.id}`}
        channelId={open.id}
        gatewayId={open.gatewayId}
        share={share}
        onOpenChat={openSessionId}
        onClose={close}
      />
    )
  return (
    <SharedList
      onOpen={(target) => {
        if (target.kind === "conversation")
          openSessionId(qualifyEntityId(target.gatewayId ?? LOCAL_GATEWAY_ID, target.id))
        else
          sidebar?.dispatch({
            type: "showShared",
            open: {
              kind: target.kind,
              id: target.id,
              ...(target.gatewayId === undefined ? {} : { gatewayId: target.gatewayId }),
            },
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
          <li key={`${each.gatewayKey}:${each.share.work.kind}:${each.share.work.id}`}>
            <SharedRow
              share={
                each.from === undefined
                  ? each.share
                  : { ...each.share, owner: personSubject(each.from) }
              }
              ownerName={offeredBy(each.from, known)}
              place={{
                gatewayKey: each.gatewayKey,
                gatewayId: reachedGatewayId(each.gatewayKey, each.route),
                title: each.title,
                away: each.away,
              }}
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

const kindLabel = {
  issue: "Issue",
  conversation: "Chat",
  channel: "Project",
} as const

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
  return from === undefined ? "Someone" : subjectName(personSubject(from), known)
}

function ownerName(share: Share, known: Parameters<typeof subjectName>[1]): string {
  return share.owner ? subjectName(share.owner, known) : "Someone"
}

/** Where a row's work is, when it is on another person's own gateway the window reaches. */
interface RowPlace {
  readonly gatewayKey: string
  readonly gatewayId: string
  /** The gateway's name, as its offer gives it. */
  readonly title: string
  readonly away: boolean
}

/**
 * One piece of work shared with the person, wherever it is: its owner and
 * access, and for work on another person's own gateway, that gateway's name
 * and whether it is away.
 */
function SharedRow({
  share,
  ownerName: owner,
  place,
  onOpen,
}: {
  share: Share
  ownerName: string
  place?: RowPlace
  onOpen: (target: OpenTarget) => void
}) {
  return (
    <button
      type="button"
      className="shared-row"
      data-shared-row={`${share.work.kind}:${share.work.id}`}
      data-shared-gateway={place?.gatewayKey}
      data-shared-away={place?.away || undefined}
      onClick={() =>
        onOpen(place ? { ...share.work, gatewayId: place.gatewayId } : share.work)
      }
    >
      <span
        className="shared-row-icon"
        role="img"
        aria-label={
          Object.hasOwn(kindLabel, share.work.kind)
            ? kindLabel[share.work.kind]
            : undefined
        }
      >
        {share.work.kind === "conversation" ? (
          share.owner ? (
            <OwnerMark owner={share.owner} name={owner} />
          ) : null
        ) : (
          <DesktopIcon name={share.work.kind === "issue" ? "tag" : "folder"} />
        )}
      </span>
      <span className="teams-row-text">
        <span className="teams-row-name">
          {share.title ??
            (Object.hasOwn(untitled, share.work.kind)
              ? untitled[share.work.kind]
              : "Untitled")}
        </span>
        <span className="teams-row-detail">
          {place ? place.title : owner} · {accessLabels[share.access]}
          {place?.away ? " · Away" : null}
        </span>
      </span>
    </button>
  )
}

export default SharedWithYouPage
