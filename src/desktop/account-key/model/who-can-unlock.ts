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
      readonly allows: "help" | "servers"
      readonly stops: Extract<
        AccountKeyChange,
        { kind: "stop_servers" | "stop_nessa_help" }
      >
    }

export const onlyMeText =
  "Nessa can’t read them, or get them back if you lose every device and your recovery code."
const serversText =
  "Stored encrypted. Our servers can unlock them for you and your agents."
const helpText = "Sign in to get them back. Nessa can open them too."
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
  const servers = value.servers === "servers"
  const settled: Unlocker = servers || value.nessaHelps ? "servers" : "only_me"
  const wanted = wantedBy(change)
  const outcome = outcomeOf(change, refusal)
  const choice = {
    kind: "choice" as const,
    requests,
    codeWaits: value.codeWaits === true,
    allows: value.nessaHelps === undefined ? ("servers" as const) : ("help" as const),
    stops:
      value.nessaHelps && !servers
        ? ({ kind: "stop_nessa_help" } as const)
        : ({ kind: "stop_servers" } as const),
  }
  const still = value.servers === "changing" ? [stillInText] : []
  if (outcome.kind === "unsure")
    return {
      ...choice,
      value: wanted ?? settled,
      text: `${refusalText(outcome.refusal)} ${about(change) === "help" ? "Nessa" : "Nessa’s servers"} may be able to unlock your things.`,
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
      wanted !== undefined
        ? [
            underWay[about(change)][wanted],
            ...(about(change) === "help" ? still : []),
          ].join(" ")
        : value.servers === "changing"
          ? changingText
          : servers
            ? serversText
            : value.nessaHelps
              ? helpText
              : onlyMeText,
    again: undefined,
    resting: outcome.kind === "busy",
  }
}

const underWay: Readonly<Record<"help" | "servers", Readonly<Record<Unlocker, string>>>> =
  {
    help: { servers: "Letting Nessa help…", only_me: "Locking Nessa out…" },
    servers: { servers: "Letting Nessa’s servers in…", only_me: lockingOutText },
  }

function about(change: HeldChange<AccountKeyChange>): "help" | "servers" {
  return change.kind !== "none" &&
    ["let_nessa_help", "stop_nessa_help"].includes(change.change.kind)
    ? "help"
    : "servers"
}

function wantedBy(change: HeldChange<AccountKeyChange>): Unlocker | undefined {
  if (change.kind === "none" || change.kind === "refused") return undefined
  switch (change.change.kind) {
    case "let_servers_unlock":
    case "let_nessa_help":
      return "servers"
    case "stop_servers":
    case "stop_nessa_help":
      return "only_me"
    default:
      return undefined
  }
}
