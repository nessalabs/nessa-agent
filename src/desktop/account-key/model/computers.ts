import type { AccountKeyChange, HeldChange, KeyDevice } from "../../cloud"
import { runOf } from "../../cloud/model/refusal"
import { againAfter, alertFor, outcomeOf, refusalText, runAfter } from "./refusals"
import type { Heard } from "./who-can-unlock"

export interface Computer extends KeyDevice {
  readonly label: string
}

export type ComputersView =
  | { readonly kind: "reading" }
  | {
      readonly kind: "unread"
      readonly text: string
      readonly runId?: string | undefined
    }
  | { readonly kind: "closed" }
  | {
      readonly kind: "list"
      readonly computers: readonly Computer[]
      readonly alert: string | undefined
      readonly runId?: string | undefined
    }
  | {
      readonly kind: "remove"
      readonly computer: Computer
      readonly step: "take_key" | "sign_out" | "sign_out_too"
      readonly busy: boolean
      readonly alert: string | undefined
      readonly runId?: string | undefined
      readonly again: "change" | "read" | undefined
    }

export function computersView(
  { value: computers, refusal }: Heard<readonly KeyDevice[]>,
  change: HeldChange<AccountKeyChange>,
  removing: Computer | undefined,
): ComputersView {
  if (refusal?.kind === "changed_since") return { kind: "closed" }
  if (computers === undefined)
    return refusal
      ? { kind: "unread", text: refusalText(refusal), runId: runOf(refusal) }
      : { kind: "reading" }
  const about =
    change.kind !== "none" &&
    (change.change.kind === "remove_device" ||
      change.change.kind === "sign_out_device") &&
    change.change.deviceId === removing?.deviceId
      ? change
      : ({ kind: "none" } as const)
  const underway = about.kind === "sending" || about.kind === "confirming"
  const listed = labelled(computers).find(
    ({ deviceId }) => deviceId === removing?.deviceId,
  )
  if (removing && (listed || underway)) {
    const outcome = outcomeOf(about, refusal)
    const computer = listed ?? removing
    return {
      kind: "remove",
      computer,
      step: stepFor(computer, removing),
      busy: outcome.kind === "busy",
      alert:
        outcome.kind === "refused" && outcome.refusal.kind === "gone"
          ? `${removing.label} was already removed.`
          : alertFor(outcome),
      runId: runAfter(outcome),
      again: againAfter(outcome),
    }
  }
  return {
    kind: "list",
    computers: labelled(computers).sort((one, other) => +other.here - +one.here),
    alert: refusal ? refusalText(refusal) : undefined,
    runId: refusal && runOf(refusal),
  }
}

function stepFor(
  now: Computer,
  asked: Computer,
): Extract<ComputersView, { kind: "remove" }>["step"] {
  if (now.opens) return "take_key"
  return asked.opens && now.opens === false ? "sign_out_too" : "sign_out"
}

function labelled(computers: readonly KeyDevice[]): Computer[] {
  const same = (one: KeyDevice, other: KeyDevice) =>
    one.name.trim().toLowerCase() === other.name.trim().toLowerCase()
  return computers.map((each) => ({
    ...each,
    label: computers.some((other) => other !== each && same(other, each))
      ? `${each.name} (${each.deviceId.slice(-4)})`
      : each.name,
  }))
}
