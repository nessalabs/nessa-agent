import type { CopiesChange, CopiesStanding, CopyingState } from "../../cloud/model/copies"
import type { HeldChange } from "../../cloud/model/held"

export interface SyncSwitch {
  readonly on: boolean | undefined
  readonly resting: boolean
  readonly full: boolean
}

const keeping: Readonly<Record<CopyingState, boolean>> = {
  off: false,
  starting: true,
  copying: true,
  up_to_date: true,
  waiting: true,
  full: true,
  stopping: false,
}

export function syncSwitch(
  standing: CopiesStanding | undefined,
  change: HeldChange<CopiesChange>,
): SyncSwitch {
  const moving = change.kind === "sending" || change.kind === "confirming"
  const asked = moving && change.change.kind === "keep_all" ? change.change.on : undefined
  const on = asked ?? (standing && keeping[standing.state])
  return {
    on,
    resting: standing === undefined || moving || change.kind === "unsure",
    full: on === true && standing?.state === "full",
  }
}
