import type { ApprovalMode, CommandFailure, HeldAccess } from "./types"

export type RefusedPick = "held" | "said" | "settled"

const REFUSED_WHILE_AT_WORK: ReadonlySet<CommandFailure | undefined> = new Set<
  CommandFailure | undefined
>(["turn-running", "approval-mode-not-applied"])

export const shownAccess = (
  held: HeldAccess | undefined,
  runsAt: ApprovalMode,
): ApprovalMode => held?.mode ?? runsAt

export const stillHeld = (
  held: HeldAccess | undefined,
  runsAt: ApprovalMode,
): HeldAccess | undefined => (held?.from === runsAt ? held : undefined)

export function refusedPick(
  pick: HeldAccess,
  refusal: {
    readonly failure: CommandFailure | undefined
    readonly atWork: boolean
    readonly runsAt: ApprovalMode
  },
): RefusedPick {
  if (!REFUSED_WHILE_AT_WORK.has(refusal.failure)) return "said"
  if (refusal.runsAt === pick.mode) return "settled"
  return refusal.atWork && refusal.runsAt === pick.from ? "held" : "said"
}
