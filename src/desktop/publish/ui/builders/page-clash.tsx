import { useEffect, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { useClock, useVisibilityPoll } from "../../../../clock"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { ago } from "../../../workspace/model/decisions"
import {
  isSamePress,
  stepAfter,
  watchMerge,
  type ClashStep,
  type MergeWatch,
} from "../../model/building"
import type { PageClash as Clash } from "../../model/clash"
import { PersonAvatar } from "../person-row"
import { ShareFrame } from "../share-frame"
import type { Sharing } from "../use-sharing"
import { isBusy, PressNote } from "./press-note"
import { useBuilding } from "./use-building"
import "../share-action.css"
import "./builders.css"

const mergeLookMs = 3_000

type OpenStep = Exclude<ClashStep, { kind: "settled" }>

const leads: Readonly<Record<OpenStep["kind"], string>> = {
  behind: "It went live while you were working. Your change isn’t in it yet.",
  merging: "Your agent is putting both changes together. You can close this.",
  failed: "Your agent couldn’t put the two changes together.",
  merged: "Your agent kept what was live and added your change.",
}

export function PageClash({
  sharing,
  name,
  onClose: onLeave,
  onSettled,
}: {
  sharing: Sharing
  name: string
  onClose: () => void
  onSettled: () => void
}) {
  const { dismiss, reread, readAfresh, isOutdated } = sharing
  const { read, change, isWaiting: isHeldUp, press, note } = useBuilding(sharing)
  const onClose = () => {
    dismiss()
    onLeave()
  }
  const [watch, setWatch] = useState<MergeWatch | null>(null)
  const page = read.kind === "read" ? read.value.page : null
  const clash = read.kind === "read" ? read.value.clash : null
  useEffect(() => {
    if (!page) return
    const next = watchMerge(watch, { page, clash, press: change, isOutdated })
    if (next?.gone === "seen" && watch?.gone === "no") readAfresh()
    setWatch(next)
  }, [watch, page, clash, change, isOutdated, readAfresh])
  const step = page ? stepAfter(watch, { page, clash }) : undefined
  useVisibilityPoll({
    enabled: step?.kind === "merging",
    intervalMs: mergeLookMs,
    onPoll: reread,
  })
  const isSettled = step?.kind === "settled" && !isBusy(change)
  useEffect(() => {
    if (!isSettled) return
    dismiss()
    onSettled()
  }, [isSettled, onSettled, dismiss])
  if (read.kind === "failed")
    return (
      <ShareFrame title={name} onClose={onClose}>
        <ReadFailure text="This page couldn’t be read." retry={read.retry} />
      </ShareFrame>
    )
  if (!step || step.kind === "settled")
    return (
      <ShareFrame title={name} onClose={onClose}>
        <p className="publish-lead" aria-busy="true">
          Looking at what changed…
        </p>
      </ShareFrame>
    )
  const isMerged = step.kind === "merged"
  const next = step.kind === "merged" ? step.publish : "merge" in step ? step.merge : null
  const isAgain =
    change.kind === "unsure" && next !== null && isSamePress(change.change, next)
  const isPublishing = change.kind !== "none" && change.change.kind === "update"
  const isMoving =
    step.kind === "merging" || (isBusy(change) && (!isMerged || isPublishing))
  return (
    <ShareFrame
      title={isMerged ? "Both changes are in" : `${step.clash.theirs.by} published first`}
      onClose={onClose}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onClose}>
            {isMerged ? "Look at it first" : step.kind === "merging" ? "Close" : "Cancel"}
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={isHeldUp || next === null}
            onClick={() => {
              if (next) press(next)
            }}
          >
            {isAgain ? "Try again" : buttonWords(step, isMoving)}
          </Button>
        </>
      }
    >
      <p className="publish-lead">{leads[step.kind]}</p>
      <Changes clash={step.clash} isMerged={isMerged} />
      <PressNote note={note} isRetriedBelow={isAgain} />
    </ShareFrame>
  )
}

function buttonWords(step: OpenStep, isWaiting: boolean): string {
  if (step.kind === "merged")
    return isWaiting ? "Publishing…" : `Publish version ${step.version}`
  if (isWaiting) return "Merging…"
  return step.kind === "failed" ? "Merge again" : "Merge with agent"
}

function Changes({
  clash: { theirs, yours },
  isMerged,
}: {
  clash: Clash
  isMerged: boolean
}) {
  const now = useClock()()
  return (
    <ul className="publish-rows">
      <Change
        personId={theirs.personId}
        who={theirs.by}
        what={theirs.what}
        when={ago(theirs.at, now)}
        state={<span className="publish-live">Live</span>}
      />
      <Change
        personId={yours.personId}
        who="You"
        what={yours.what}
        when={ago(yours.at, now)}
        state={isMerged ? "Merged" : "Not published"}
      />
    </ul>
  )
}

function Change({
  personId,
  who,
  what,
  when,
  state,
}: {
  personId: string
  who: string
  what: string | undefined
  when: string
  state: ReactNode
}) {
  return (
    <li className="publish-row">
      <PersonAvatar person={{ personId, name: who }} />
      <span className="publish-row-text">
        <span className="publish-row-name">{what ?? who}</span>
        <small>{what === undefined ? when : `${who} · ${when}`}</small>
      </span>
      <span className="publish-quiet">{state}</span>
    </li>
  )
}
