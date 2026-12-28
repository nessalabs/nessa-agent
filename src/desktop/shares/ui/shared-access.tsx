import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons"
import { tooltip } from "../../ui/tooltip"
import type { Viewer } from "../../workspace/model/viewer"
import {
  dayLabel,
  personSubject,
  reachingShare,
  subjectName,
  type Candidates,
  type Share,
  type ShareSubject,
  type SharedWork,
} from "../model/shares"
import { useSharedPlace, type SharedPlace } from "./shares-context"
import "./shares.css"

export function useEnded(work: SharedWork, gatewayId?: string) {
  const place = useSharedPlace(gatewayId)
  const { read, reread, asked, askedAt } = place
  const [opened] = useState(asked)
  const value = read.kind === "read" ? read.value : undefined
  const unlisted =
    value !== undefined &&
    askedAt(value) > opened &&
    !value.more &&
    reachingShare(value, work) === undefined
  const [endedAfter, setEndedAfter] = useState<number | undefined>(undefined)
  const listedAgain =
    endedAfter !== undefined &&
    !place.gone &&
    value !== undefined &&
    askedAt(value) > endedAfter &&
    reachingShare(value, work) !== undefined
  const ended = place.gone || unlisted || (endedAfter !== undefined && !listedAgain)
  if (ended && endedAfter === undefined) setEndedAfter(asked())
  if (listedAgain) setEndedAfter(undefined)
  return { ended, refuse: reread, away: place.away, place }
}

export function placeNames(
  place: SharedPlace,
  owner: ShareSubject,
  known: Candidates | undefined,
): { owner: string; of: (personId: string) => string } {
  const person = (id: string) => subjectName(personSubject(id), known)
  const from = place.from
  if (from === undefined && place.title !== undefined) {
    const shared = place.title
    return { owner: shared, of: (id) => (id === owner.id ? shared : person(id)) }
  }
  if (from === undefined)
    return {
      owner: subjectName(
        owner.kind === "person" && owner.organizationId === undefined
          ? personSubject(owner.id)
          : owner,
        known,
      ),
      of: person,
    }
  return {
    owner: subjectName(from, known),
    of: (id) => (id === owner.id ? subjectName(from, known) : person(id)),
  }
}

export function useLastShare(share: Share | undefined): Share | undefined {
  const [last, setLast] = useState(share)
  if (share && share !== last) setLast(share)
  return share ?? last
}

export function AccessEnded({
  title,
  endsAtMs,
  onClose,
}: {
  title: string | undefined
  endsAtMs: number | undefined
  onClose: () => void
}) {
  const what = title ?? "this"
  return (
    <div className="shared-ended" data-shared-ended role="status">
      <p>
        {endsAtMs === undefined
          ? `Your access to ${what} ended`
          : `Your access to ${what} ended ${dayLabel(endsAtMs)}`}
      </p>
      <Button variant="tinted" size="30" onClick={onClose}>
        Close
      </Button>
    </div>
  )
}

export function SharedAway({
  name,
  what,
}: {
  name: string | undefined
  what: "project" | "issue"
}) {
  const words = `${name ?? "This gateway"} is away. This ${what} opens again when it’s back.`
  return (
    <span
      className="shared-away-mark"
      role="status"
      tabIndex={0}
      data-shared-away
      {...tooltip(words)}
    >
      <DesktopIcon name="disconnect" />
      <span className="sr-only">{words}</span>
    </span>
  )
}

export function useSharedViewer(
  work: SharedWork,
  opened: Share | undefined,
  gatewayId?: string,
) {
  const { ended, refuse, away, place } = useEnded(work, gatewayId)
  const received = place.read
  const reach = received.kind === "read" ? reachingShare(received.value, work) : opened
  const share = useLastShare(reach ?? opened)
  const viewer: Viewer | undefined = share?.access
  return { share, viewer, ended, refuse, away, place }
}
