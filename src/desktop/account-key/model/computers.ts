import type { AccountKeyChange, HeldChange, KeyDevice } from "../../cloud"
import { againAfter, alertFor, outcomeOf, refusalText } from "./refusals"
import type { Heard } from "./who-can-unlock"

export type ComputersView =
  | { readonly kind: "reading" }
  | { readonly kind: "unread"; readonly text: string }
  | { readonly kind: "closed" }
  | {
      readonly kind: "list"
      readonly computers: readonly KeyDevice[]
      readonly alert: string | undefined
    }
  | {
      readonly kind: "remove"
      readonly computer: KeyDevice
      readonly busy: boolean
      readonly alert: string | undefined
      readonly again: "change" | "read" | undefined
    }

export function computersView(
  { value: computers, refusal }: Heard<readonly KeyDevice[]>,
  change: HeldChange<AccountKeyChange>,
  removing: KeyDevice | undefined,
): ComputersView {
  if (refusal?.kind === "changed_since") return { kind: "closed" }
  if (computers === undefined)
    return refusal ? { kind: "unread", text: refusalText(refusal) } : { kind: "reading" }
  const about =
    change.kind !== "none" &&
    change.change.kind === "remove_device" &&
    change.change.deviceId === removing?.deviceId
      ? change
      : ({ kind: "none" } as const)
  const underway = about.kind === "sending" || about.kind === "confirming"
  const listed = computers.some(({ deviceId }) => deviceId === removing?.deviceId)
  if (removing && (listed || underway)) {
    const outcome = outcomeOf(about, refusal)
    return {
      kind: "remove",
      computer: removing,
      busy: outcome.kind === "busy",
      alert:
        outcome.kind === "refused" && outcome.refusal.kind === "gone"
          ? `${removing.name} was already removed.`
          : alertFor(outcome),
      again: againAfter(outcome),
    }
  }
  return {
    kind: "list",
    computers: [...computers].sort((one, other) => +other.here - +one.here),
    alert: refusal ? refusalText(refusal) : undefined,
  }
}
