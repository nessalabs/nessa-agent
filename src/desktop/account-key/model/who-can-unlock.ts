import type {
  AccountKeyChange,
  AccountKeyStanding,
  CloudRefusal,
  HeldChange,
  KeyRequest,
} from "../../cloud"
import { runOf } from "../../cloud/model/refusal"
import { outcomeOf, refusalText } from "./refusals"

export type Unlocker = "only_me" | "servers"

export interface Heard<T> {
  readonly value: T | undefined
  readonly refusal: CloudRefusal | undefined
}

export type HeardStanding = Heard<AccountKeyStanding>

export type WhoCanUnlock =
  | { readonly kind: "nothing" }
  | {
      readonly kind: "unread"
      readonly text: string
      readonly runId?: string | undefined
    }
  | { readonly kind: "closed"; readonly asked: boolean; readonly text: string }
  | { readonly kind: "replaced"; readonly text: string }
  | {
      readonly kind: "choice"
      readonly value: Unlocker
      readonly text: string
      readonly runId?: string | undefined
      readonly again: "read" | "change" | undefined
      readonly resting: boolean
      readonly requests: readonly KeyRequest[]
      readonly codeWaits: boolean
    }

export const onlyMeText =
  "Nessa can’t read them. Lose every device and your recovery code, and they’re gone."
const serversText =
  "Stored encrypted. Our servers can unlock them for you and your agents."
const lockingOutText =
  "Locking Nessa’s servers out. They can still unlock your things until this finishes."

const changingText =
  "Changing your keys. Until this finishes, Nessa’s servers may still be able to unlock your things."

const stillInText = "Nessa’s servers may still be able to unlock your things."

export function whoCanUnlock(
  { value, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
): WhoCanUnlock {
  if (refusal?.kind === "locked" || refusal?.kind === "signed_out")
    return { kind: "nothing" }
  if (value === undefined)
    return refusal
      ? { kind: "unread", text: refusalText(refusal), runId: runOf(refusal) }
      : { kind: "nothing" }
  if (value.kind === "none") return { kind: "nothing" }
  if (value.kind === "replaced")
    return {
      kind: "replaced",
      text: "One of your devices replaced the key to your things. Nothing is synced here until you check.",
    }
  if (value.kind !== "open")
    return {
      kind: "closed",
      asked: value.kind === "waiting",
      text:
        value.kind === "waiting"
          ? "Waiting for one of your devices to let this computer in."
          : "Your synced artifacts are locked on this computer.",
    }
  const { requests } = value
  const settled: Unlocker = value.servers === "servers" ? "servers" : "only_me"
  const wanted = wantedBy(change)
  const outcome = outcomeOf(change, refusal)
  const choice = {
    kind: "choice" as const,
    requests,
    codeWaits: value.codeWaits === true,
  }
  const still = value.servers === "changing" ? [stillInText] : []
  if (outcome.kind === "unsure")
    return {
      ...choice,
      value: wanted ?? settled,
      text: `${refusalText(outcome.refusal)} Nessa’s servers may be able to unlock your things.`,
      runId: runOf(outcome.refusal),
      again: "change",
      resting: true,
    }
  if (refusal)
    return {
      ...choice,
      value: settled,
      text: [refusalText(refusal), ...still].join(" "),
      runId: runOf(refusal),
      again: "read",
      resting: true,
    }
  if (outcome.kind === "refused")
    return {
      ...choice,
      value: settled,
      text: [refusalText(outcome.refusal), "Nothing changed.", ...still].join(" "),
      again: undefined,
      resting: false,
    }
  return {
    ...choice,
    value: wanted ?? settled,
    text:
      wanted === "servers"
        ? "Letting Nessa’s servers in…"
        : wanted === "only_me"
          ? lockingOutText
          : value.servers === "changing"
            ? changingText
            : settled === "servers"
              ? serversText
              : onlyMeText,
    again: undefined,
    resting: outcome.kind === "busy",
  }
}

function wantedBy(change: HeldChange<AccountKeyChange>): Unlocker | undefined {
  if (change.kind === "none" || change.kind === "refused") return undefined
  switch (change.change.kind) {
    case "let_servers_unlock":
      return "servers"
    case "stop_servers":
      return "only_me"
    default:
      return undefined
  }
}
