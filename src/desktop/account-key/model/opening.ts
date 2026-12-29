import type { AccountKeyChange, AccountKeyStanding, HeldChange } from "../../cloud"
import type { HeardStanding } from "./who-can-unlock"
import { runOf } from "../../cloud/model/refusal"
import { outcomeOf, refusalText, runAfter, type Outcome } from "./refusals"

export interface OpeningSession {
  readonly was: AccountKeyStanding["kind"] | undefined
  readonly stopped: boolean
  readonly ended: boolean
}

export const newSession: OpeningSession = {
  was: undefined,
  stopped: false,
  ended: false,
}

export function sawStanding(
  session: OpeningSession,
  now: AccountKeyStanding["kind"] | undefined,
  change: HeldChange<AccountKeyChange>,
): OpeningSession {
  const outcome = outcomeOf(change, undefined).kind
  const stopped =
    change.kind !== "none" && change.change.kind === "stop_asking"
      ? outcome !== "refused"
      : session.stopped
  if (now === undefined || now === session.was)
    return stopped === session.stopped ? session : { ...session, stopped }
  return {
    was: now,
    stopped: false,
    ended: now === "locked" && session.was === "waiting" && !stopped,
  }
}

export type OpeningStep = "ask" | "code" | "lost"

export type OpeningView =
  | { readonly kind: "reading" }
  | {
      readonly kind: "unread"
      readonly text: string
      readonly runId?: string | undefined
    }
  | { readonly kind: "done" }
  | (Asked & { readonly kind: "ask"; readonly nessaHelps: boolean })
  | (Asked & { readonly kind: "code" })
  | (Asked & { readonly kind: "lost" })
  | { readonly kind: "make_code"; readonly confirmed: AccountKeyChange }
  | (Asked & { readonly kind: "asking" })
  | (Asked & {
      readonly kind: "compare"
      readonly requestId: string
      readonly number: string
    })
  | (Asked & { readonly kind: "approving"; readonly number: string })

interface Asked {
  readonly devices: readonly string[]
  readonly busy: boolean
  readonly alert: string | undefined
  readonly runId?: string | undefined
  readonly again: "change" | "read" | undefined
}

export function openingView(
  { value: standing, refusal }: HeardStanding,
  change: HeldChange<AccountKeyChange>,
  step: OpeningStep,
  session: OpeningSession,
  vaultHere: boolean,
): OpeningView {
  if (standing === undefined)
    return refusal
      ? { kind: "unread", text: refusalText(refusal), runId: runOf(refusal) }
      : { kind: "reading" }
  if (standing.kind !== "locked" && standing.kind !== "waiting") return { kind: "done" }
  const { devices } = standing
  const outcome = outcomeOf(change, refusal)
  const base: Asked = {
    devices,
    busy: outcome.kind === "busy",
    alert: alertFor(change, outcome, session.ended && step === "ask"),
    runId: runAfter(outcome),
    again:
      outcome.kind === "unsure"
        ? "change"
        : outcome.kind === "unread"
          ? "read"
          : undefined,
  }
  if (step === "code") return { ...base, kind: "code" }
  if (step === "lost")
    return outcome.kind === "refused" &&
      outcome.refusal.kind === "recovery_code_missing" &&
      change.kind === "refused" &&
      change.change.kind === "start_over" &&
      vaultHere
      ? { kind: "make_code", confirmed: change.change }
      : { ...base, kind: "lost" }
  if (standing.kind === "locked")
    return { ...base, kind: "ask", nessaHelps: standing.nessaHelps === true }
  const { number, requestId, confirmed } = standing
  if (number === undefined) return { ...base, kind: "asking" }
  return confirmed
    ? { ...base, kind: "approving", number }
    : { ...base, kind: "compare", number, requestId }
}

function alertFor(
  change: HeldChange<AccountKeyChange>,
  outcome: Outcome,
  ended: boolean,
): string | undefined {
  const about = change.kind === "none" ? undefined : change.change.kind
  if (
    ended &&
    (about === undefined || (about === "stop_asking" && change.kind === "refused"))
  )
    return "None of your devices let this computer in. Ask again, or use your recovery code."
  if (outcome.kind === "none") return undefined
  if (outcome.kind === "unread") return refusalText(outcome.refusal)
  if (outcome.kind === "busy") return undefined
  if (outcome.kind === "unsure") return `${refusalText(outcome.refusal)} Try again.`
  if (outcome.refusal.kind === "gone")
    return "That took too long. Ask again, or use your recovery code."
  return outcome.refusal.kind === "wrong_code" && about === "confirm"
    ? "The number changed. Compare it again."
    : refusalText(outcome.refusal)
}

export function anyOf(devices: readonly string[]): string {
  if (devices.length === 0) return "one of your other devices"
  return new Intl.ListFormat("en", { type: "disjunction" }).format(devices)
}
