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
  readonly boxes: readonly CloudBox[]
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
const STILL_RUNS = " It may still run and cost money."
const ASKING = `No clear answer yet. ${MAY_EXIST}`

function costs(box: CloudBox): string {
  return box.mayRun ? STILL_RUNS : ""
}

function refusedNote(box: CloudBox, cloud: string): string | undefined {
  switch (box.refusedFor) {
    case "another_machine":
      return `Its own machine is gone, and ${cloud} has another one under its name.${costs(box)}`
    case "not_as_agreed":
      return `Its machine isn’t what Nessa asked for. It’s kept, because it may hold your work.${costs(box)}`
    case "lost_its_label":
      return undefined
    default:
      return "Its machine is gone."
  }
}

function troubleOf(box: CloudBox, cloud: string): string | undefined {
  if (box.onAnotherAccount)
    return `Made with another ${cloud} account, which isn’t connected.${costs(box)}`
  switch (box.state) {
    case "asking":
      return ASKING
    case "setting_up":
      return `Nessa isn’t set up on its machine yet.${costs(box)}`
    case "refused":
      return refusedNote(box, cloud)
    case "removing":
      return `Being removed. Nessa asks ${cloud} again until nothing is left of it.${costs(box)}`
    case "failed":
      return "It has no machine."
    case "stopping":
      return `${cloud} was asked to stop it and hasn’t said that it did.${costs(box)}`
    case "running":
    case "sleeping":
      return undefined
  }
}

export function cloudBoxNote(box: CloudBox, cloud: string): string | undefined {
  const notes = [troubleOf(box, cloud)]
  if (box.lostItsLabel)
    notes.push(
      `Nessa can’t delete its machine${box.machine ? ` (${box.machine})` : ""} any more. Delete it on ${cloud}’s site; it costs money until then.`,
    )
  if (box.extraMachines.length > 0) {
    const several = box.extraMachines.length > 1
    notes.push(
      `${cloud} has ${several ? "more machines" : "another machine"} for it: ${box.extraMachines.join(", ")}. ${several ? "Each" : "It"} may cost money. Deleting the box deletes ${several ? "them" : "it"} too.`,
    )
  }
  const said = notes.filter((note) => note !== undefined)
  return said.length > 0 ? said.join(" ") : undefined
}

export function connectedBoxDetail(
  detail: string | undefined,
  note: string | undefined,
): string {
  const vague = detail === GONE_DETAIL || detail === REFUSED_BY_CLOUD_DETAIL
  const said = detail?.includes(MAY_EXIST)
    ? note?.replace(ASKING, "").replace(STILL_RUNS, "")
    : note
  return [note && vague ? undefined : detail, said].filter(Boolean).join(" ")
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
  cloud_not_configured:
    "No account of this box’s cloud is connected. Connect it in Devices.",
  cloud_box_not_found: "Nessa doesn’t have this box any more.",
  cloud_box_not_active: "This box isn’t set up. Try again, or delete it.",
  cloud_box_active_work:
    "Still at work: a chat, command or terminal runs here. Sleep it once that finishes.",
  cloud_box_in_use:
    "A project starts its new chats here. Switch it to This Mac in its Where it runs first.",
  cloud_box_stopping:
    "Its machine is still starting or stopping. Try again in a few minutes.",
  cloud_box_still_running: "The cloud didn’t stop it, so it still runs. Try again.",
  cloud_box_being_removed: "This box is being removed.",
  cloud_box_on_another_account:
    "This box was made with a cloud account that isn’t connected. Connect that account to use it.",
  cloud_box_on_this_account: "This box’s own cloud account is connected. Delete the box.",
  cloud_box_not_offered: "This cloud can’t make that box.",
  cloud_box_not_running: "The box isn’t running yet. Try again.",
  cloud_box_held: "The box is being moved. Try again later.",
  cloud_box_sign_in_refused:
    "The cloud no longer accepts this sign-in. A box that was running may still run and cost money. Sign in again.",
  cloud_box_no_funds:
    "The cloud account has no money or room left for this. A box that was running may still run. Check it on the cloud’s site.",
  cloud_box_account_not_ready: "The cloud account isn’t ready to make boxes. Try again.",
  cloud_box_no_clear_answer: `The cloud didn’t answer clearly. ${MAY_EXIST} Nessa keeps looking. Try again, or delete the box.`,
  cloud_box_several_machines:
    "The cloud has more than one machine for this box, and each may cost money. Settings › Gateways shows them.",
  cloud_box_still_being_set_up: "The machine is still being set up. Try again.",
  cloud_box_admission_refused:
    "The machine isn’t what Nessa asked for, so Nessa doesn’t use it. Settings › Gateways shows what is left of it.",
  cloud_box_machine_gone: "The cloud no longer has this box’s machine.",
  cloud_box_another_machine:
    "This box’s own machine is gone, and the cloud has another one under its name.",
  cloud_box_lost_its_label:
    "This box’s machine no longer carries Nessa’s label, so Nessa can’t use or delete it. Delete it on the cloud’s site; it costs money until then.",
  cloud_box_image_missing:
    "The cloud no longer has the system Nessa starts boxes from. Update Nessa.",
  cloud_box_bootstrap_failed:
    "Nessa couldn’t set the box up. Its machine is there and costs money. Try again, or delete the box.",
  cloud_box_storage_unavailable: `Nessa couldn’t read or save its own records. ${MAY_EXIST} Try again.`,
}

const WORTH_ASKING_AGAIN: ReadonlySet<string> = new Set([
  "cloud_box_bootstrap_failed",
  "cloud_box_not_running",
  "cloud_box_still_being_set_up",
])

function refusalOf(error: unknown): string | undefined {
  const refusal =
    typeof error === "object" && error !== null && "refusal" in error
      ? error.refusal
      : undefined
  return typeof refusal === "string" ? refusal : undefined
}

export function cloudBoxRefusalWords(error: unknown): string | undefined {
  const refusal = refusalOf(error)
  if (refusal === undefined || !Object.hasOwn(REFUSAL_WORDS, refusal)) return undefined
  const unchanged =
    typeof error === "object" &&
    error !== null &&
    "changedNothing" in error &&
    error.changedNothing === true
  const words = REFUSAL_WORDS[refusal]
  return refusal === "cloud_box_not_offered" && unchanged
    ? `${words} Nothing was changed.`
    : words
}

export function hasNoCloudBoxes(error: unknown): boolean {
  return refusalOf(error) === "cloud_not_configured"
}

export function cloudBoxRefusalIsFinal(error: unknown): boolean {
  const refusal = refusalOf(error)
  return refusal !== undefined && !WORTH_ASKING_AGAIN.has(refusal)
}
