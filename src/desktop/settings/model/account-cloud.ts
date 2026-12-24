import type { CopiesChange, CopiesStanding } from "../../cloud/model/copies"
import type { HeldChange } from "../../cloud/model/held"
import { higherPlanHelps, storageFull } from "../../cloud/model/limit-words"
import { runOf, type CloudRefusal } from "../../cloud/model/refusal"
import { aHigherPlanHelps, type CloudUsage } from "../../cloud/model/usage"
import { syncSwitch } from "./cloud-sync"

export interface Heard<T> {
  readonly value: T | undefined
  readonly refusal: CloudRefusal | undefined
  readonly asking: boolean
}

export interface UsageView {
  readonly usage: CloudUsage | undefined
  readonly reading: boolean
  readonly line: string | undefined
  readonly runId?: string | undefined
  readonly signIn: boolean
}

export interface SyncView {
  readonly text: string | undefined
  readonly runId?: string | undefined
  readonly again: "read" | "change" | undefined
  readonly on: boolean | undefined
  readonly resting: boolean
}

export interface AccountCloudView {
  readonly usage: UsageView | undefined
  readonly sync: SyncView | undefined
}

export function accountCloudView({
  usage,
  standing,
  change,
  opening,
}: {
  usage: Heard<CloudUsage> | undefined
  standing: Heard<CopiesStanding> | undefined
  change: HeldChange<CopiesChange>
  opening: boolean
}): AccountCloudView {
  const lostAccount = [usage?.refusal, standing?.refusal].find(accountRefused)
  const numbers = lostAccount ? undefined : usage?.value
  const refusal = usage && (lostAccount ?? usage.refusal)
  const failed = refusal && readReason(refusal)
  const line = usage?.asking && numbers ? undefined : failed
  const sync = standing && syncView(standing, change, opening, line, usage?.value?.tier)
  const saidBelow =
    numbers !== undefined &&
    change.kind === "unsure" &&
    line !== undefined &&
    changeReason(change.refusal) === line
  return {
    usage: usage && {
      usage: numbers,
      reading: numbers === undefined && line === undefined,
      line: saidBelow && standing ? undefined : line,
      runId: refusal && line && !(saidBelow && standing) ? runOf(refusal) : undefined,
      signIn: refusal?.kind === "signed_out",
    },
    sync:
      sync && saidBelow
        ? { ...sync, text: unsureText(changeReason(change.refusal)) }
        : sync,
  }
}

export function accountRefused(refusal: CloudRefusal | undefined): boolean {
  return refusal?.kind === "locked" || refusal?.kind === "signed_out"
}

function syncView(
  standing: Heard<CopiesStanding>,
  change: HeldChange<CopiesChange>,
  opening: boolean,
  said: string | undefined,
  tier: CloudUsage["tier"] | undefined,
): SyncView {
  const { on, resting, full } = syncSwitch(standing.value, change)
  const unsaid = (reason: string | undefined) => (reason === said ? undefined : reason)
  const view = { on, resting: resting || opening || standing.refusal !== undefined }
  if (change.kind === "unsure")
    return {
      ...view,
      text: unsureText(unsaid(changeReason(change.refusal))),
      runId: runOf(change.refusal),
      again: "change",
    }
  if (standing.refusal) {
    const read = standing.asking ? undefined : unsaid(readReason(standing.refusal))
    const refused =
      change.kind === "refused" ? [unsaid(changeReason(change.refusal)), unchanged] : []
    return {
      ...view,
      text: [...new Set([...refused, read])].filter(Boolean).join(" ") || undefined,
      runId: read && runOf(standing.refusal),
      again: read === undefined || !mayPass(standing.refusal) ? undefined : "read",
    }
  }
  if (change.kind === "refused") {
    const reason = changeReason(change.refusal)
    return {
      ...view,
      text: [unsaid(reason), unchanged].filter(Boolean).join(" "),
      again: undefined,
    }
  }
  return {
    ...view,
    text: full ? fullText(tier) : undefined,
    again: undefined,
  }
}

function fullText(tier: CloudUsage["tier"] | undefined): string {
  const help = tier && aHigherPlanHelps(tier) ? ` ${higherPlanHelps}` : ""
  return `${storageFull} New artifacts stay on this computer.${help}`
}

function mayPass(refusal: CloudRefusal): boolean {
  return refusal.kind !== "not_your_account"
}

function unsureText(reason: string | undefined): string {
  return [reason, "This may not have changed."].filter(Boolean).join(" ")
}

const unchanged = "Syncing didn’t change."
const unanswered = "Nessa Cloud didn’t answer."

function readReason(refusal: CloudRefusal): string {
  return changeReason(refusal) ?? unanswered
}

function changeReason(refusal: CloudRefusal): string | undefined {
  switch (refusal.kind) {
    case "offline":
      return "You’re offline."
    case "signed_out":
      return "Your Nessa Cloud session expired."
    case "locked":
      return "Nessa is locked."
    case "not_your_account":
      return "Only the person who signed in here can sync."
    case "limit_reached":
      return storageFull
    case "unanswered":
    case "malformed":
    case "unavailable":
      return unanswered
    default:
      return undefined
  }
}
