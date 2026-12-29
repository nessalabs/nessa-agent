import type { CloudBoxMetadata } from "./gateway-id"
import {
  GONE_DETAIL,
  REFUSED_BY_CLOUD_DETAIL,
  type CloudBoxRecordedState,
} from "./gateway-entry"

export type CloudKind = CloudBoxMetadata["cloud"]

export type CloudBoxState =
  | "asking"
  | "setting_up"
  | "running"
  | "stopping"
  | "sleeping"
  | "refused"
  | "removing"
  | "failed"

export interface CloudBox {
  readonly boxId: string
  readonly name: string
  readonly cloud: CloudKind
  readonly machine?: string
  readonly state: CloudBoxState
  readonly mayRun: boolean
  readonly refusedFor?: "gone" | "another_machine" | "not_as_agreed" | "lost_its_label"
  readonly extraMachines: readonly string[]
  readonly lostItsLabel: boolean
  readonly onAnotherAccount: boolean
}

export interface CloudMachine {
  readonly cloud: CloudKind
  readonly id: string
}

export interface CloudBoxListing {
  readonly items: readonly CloudBox[]
  readonly otherMachines: readonly CloudMachine[]
  readonly unread: readonly CloudKind[]
}

export function recordedStateOf(state: CloudBoxState): CloudBoxRecordedState {
  switch (state) {
    case "asking":
    case "setting_up":
      return "provisioning"
    case "stopping":
    case "sleeping":
      return "sleeping"
    case "removing":
    case "failed":
      return "deleted"
    case "running":
    case "refused":
      return state
  }
}

export type CloudBoxAction = "tryAgain" | "connect" | "delete" | "takeOff"

const MAY_EXIST = "A machine may exist and cost money."
const ASKING = "Checking for a machine"
const STILL_RUNS = "May still run"
const BETWEEN = " · "

function refusedNote(box: CloudBox, cloud: string): string | undefined {
  switch (box.refusedFor) {
    case "another_machine":
      return `Its machine is gone, and ${cloud} has another one under its name`
    case "not_as_agreed":
      return "Not the machine Nessa asked for. Kept, because it may hold your work"
    case "lost_its_label":
      return undefined
    default:
      return "Its machine is gone"
  }
}

function troubleOf(box: CloudBox, cloud: string): string | undefined {
  if (box.onAnotherAccount) return "From an account you’re not signed in to"
  switch (box.state) {
    case "asking":
      return ASKING
    case "setting_up":
      return "Nessa isn’t set up on it yet"
    case "refused":
      return refusedNote(box, cloud)
    case "removing":
      return "Being removed"
    case "failed":
      return "No machine"
    case "stopping":
      return `${cloud} hasn’t stopped it yet`
    case "running":
    case "sleeping":
      return undefined
  }
}

const mayRunUnseen: ReadonlySet<CloudBoxState> = new Set([
  "setting_up",
  "refused",
  "removing",
  "stopping",
])

export function cloudBoxNotes(box: CloudBox, cloud: string): readonly string[] {
  const notes = [troubleOf(box, cloud)]
  if (box.lostItsLabel)
    notes.push(`Delete ${box.machine ?? "its machine"} on ${cloud}’s site`)
  else if (box.mayRun && (box.onAnotherAccount || mayRunUnseen.has(box.state)))
    notes.push(STILL_RUNS)
  if (box.extraMachines.length > 0)
    notes.push(
      `Also has ${box.extraMachines.length > 1 ? "unused machines" : "an unused machine"}: ${box.extraMachines.join(", ")}`,
    )
  return notes.filter((note) => note !== undefined)
}

export function mayCost(box: CloudBox): boolean {
  return box.state !== "failed" || box.mayRun || box.extraMachines.length > 0
}

export function connectedBoxDetail(
  detail: string | undefined,
  notes: readonly string[],
): string {
  const vague = detail === GONE_DETAIL || detail === REFUSED_BY_CLOUD_DETAIL
  const said = detail?.includes(MAY_EXIST)
    ? notes.filter((note) => note !== ASKING && note !== STILL_RUNS)
    : notes
  if (!detail || (vague && said.length > 0)) return said.join(BETWEEN)
  if (said.length === 0) return detail
  return [detail.replace(/\.$/, ""), ...said].join(BETWEEN)
}

export function cloudBoxActions(box: CloudBox): readonly CloudBoxAction[] {
  if (box.onAnotherAccount) return ["takeOff"]
  if (box.state === "removing") return []
  const again = ["running", "sleeping", "stopping"].includes(box.state)
    ? "connect"
    : "tryAgain"
  return box.lostItsLabel ? [again] : [again, "delete"]
}

const REFUSAL_WORDS: Readonly<Record<string, string>> = {
  vault_locked: "Your saved sign-ins are locked. Unlock them, then try again.",
  box_provider_not_connected:
    "No account of this box’s cloud is connected. Connect one in Settings › Accounts.",
  box_not_found: "Nessa doesn’t have this box any more.",
  box_not_active: "This box isn’t set up. Try again, or delete it.",
  box_active_work:
    "Still at work: a chat, command or terminal runs here. Sleep it once that finishes.",
  box_in_use:
    "A project starts its new chats here. Switch it to This Mac in its Where it runs first.",
  box_stopping: "Its machine is still starting or stopping. Try again in a few minutes.",
  box_still_running: "The cloud didn’t stop it, so it still runs. Try again.",
  box_being_removed: "This box is being removed.",
  box_on_another_account:
    "This box was made with a cloud account that isn’t connected. Connect that account to use it.",
  box_on_this_account: "This box’s own cloud account is connected. Delete the box.",
  box_not_offered: "This cloud can’t make that box.",
  box_not_running: "The box isn’t running yet. Try again.",
  box_held: "The box is being moved. Try again later.",
  box_sign_in_refused:
    "The cloud no longer accepts this sign-in. A box that was running may still run and cost money. Sign in again.",
  box_no_funds:
    "The cloud account has no money or room left for this. A box that was running may still run. Check it on the cloud’s site.",
  box_account_not_ready: "The cloud account isn’t ready to make boxes. Try again.",
  box_no_clear_answer: `The cloud didn’t answer clearly. ${MAY_EXIST} Nessa keeps looking. Try again, or delete the box.`,
  box_several_machines:
    "The cloud has more than one machine for this box, and each may cost money. Settings lists your boxes.",
  box_still_being_set_up: "The machine is still being set up. Try again.",
  box_admission_refused:
    "The machine isn’t what Nessa asked for, so Nessa doesn’t use it. Settings lists what is left of it with your boxes.",
  box_machine_gone: "The cloud no longer has this box’s machine.",
  box_another_machine:
    "This box’s own machine is gone, and the cloud has another one under its name.",
  box_lost_its_label:
    "This box’s machine no longer carries Nessa’s label, so Nessa can’t use or delete it. Delete it on the cloud’s site; it costs money until then.",
  box_image_missing:
    "The cloud no longer has the system Nessa starts boxes from. Update Nessa.",
  box_no_release:
    "A new box needs Nessa’s published version, and Nessa couldn’t get it. No machine was made.",
  box_bootstrap_failed:
    "Nessa couldn’t set the box up. Its machine is there and costs money. Try again, or delete the box.",
  unavailable: `Nessa couldn’t read or save its own records. ${MAY_EXIST} Try again.`,
}

const WORTH_ASKING_AGAIN: ReadonlySet<string> = new Set([
  "box_bootstrap_failed",
  "box_not_running",
  "box_still_being_set_up",
])

function refusalOf(error: unknown): string | undefined {
  const refusal =
    typeof error === "object" && error !== null && "refusal" in error
      ? error.refusal
      : undefined
  return typeof refusal === "string" ? refusal : undefined
}

const changedNothing = (error: unknown): boolean =>
  typeof error === "object" &&
  error !== null &&
  "changedNothing" in error &&
  error.changedNothing === true

export const cloudBoxMayBeLeft = (error: unknown): boolean => !changedNothing(error)

export function cloudBoxRefusalWords(error: unknown): string | undefined {
  const refusal = refusalOf(error)
  if (refusal === undefined || !Object.hasOwn(REFUSAL_WORDS, refusal)) return undefined
  const words = REFUSAL_WORDS[refusal]
  return refusal === "box_not_offered" && changedNothing(error)
    ? `${words} Nothing was changed.`
    : words
}

export function hasNoCloudBoxes(error: unknown): boolean {
  return refusalOf(error) === "box_provider_not_connected"
}

export function cloudBoxRefusalIsFinal(error: unknown): boolean {
  const refusal = refusalOf(error)
  return refusal !== undefined && !WORTH_ASKING_AGAIN.has(refusal)
}
