import { useEffect, type ReactNode } from "react"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { Button } from "@nessa-ui/react/button"
import { useClock } from "../../../../clock"
import { ReadFailure } from "../../../teams/ui/read-failure"
import { ago } from "../../../workspace/model/decisions"
import { clashStep, isSamePress, type ClashStep } from "../../model/building"
import type { PageClash as Clash } from "../../model/clash"
import { ShareFrame } from "../share-frame"
import type { Sharing } from "../use-sharing"
import { isBusy, PressNote } from "./press-note"
import { useBuilding } from "./use-building"
import "./builders.css"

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
  const { dismiss } = sharing
  const { read, change, isWaiting: isHeldUp, press, note } = useBuilding(sharing)
  const onClose = () => {
    dismiss()
    onLeave()
  }
  const step = read.kind === "read" ? clashStep(read.value) : undefined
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
        <p className="building-lead" aria-busy="true">
          Looking at what changed…
        </p>
      </ShareFrame>
    )
  const isMerged = step.kind === "merged"
  const next = step.kind === "merged" ? step.publish : "merge" in step ? step.merge : null
  const isAgain =
    change.kind === "unsure" && next !== null && isSamePress(change.change, next)
  const isMoving = isBusy(change) || step.kind === "merging"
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
      <p className="building-lead">{leads[step.kind]}</p>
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
    <ul className="building-rows">
      <Change
        personId={theirs.personId}
        who={theirs.by}
        what={theirs.what}
        when={ago(theirs.at, now)}
        state={<span className="building-live">Live</span>}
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
    <li className="building-row">
      <RandomAvatar className="building-avatar" seed={personId} name={who} />
      <span className="building-row-text">
        <span className="building-row-name">{what ?? who}</span>
        <small>{what === undefined ? when : `${who} · ${when}`}</small>
      </span>
      <span className="building-state">{state}</span>
    </li>
  )
}
