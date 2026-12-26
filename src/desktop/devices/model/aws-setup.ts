import type { AwsProfile } from "./aws-sign-in"
import { awsGroups, groupOf, type AwsGroupId, type AwsSizes } from "./aws-stack"

/** One resource a change set touches, as far as the page reads it. */
export interface AwsChange {
  readonly logicalId: string
  readonly action: "add" | "modify" | "remove"
  readonly replaces: boolean
}

/** Where the gateway says the open setup stands. */
export type AwsStep =
  | "looking"
  | "foreign"
  | "offering"
  | "planning"
  | "shown"
  | "executing"
  | "following"
  | "protecting"
  | "verifying"
  | "removable"
  | "removing"
  | "ready"
  | "undone"
  | "notServing"

/** The open setup, as far as the page reads it. */
export interface AwsSetupView {
  readonly step: AwsStep
  readonly offer?: "create" | "update"
  readonly release: string
  readonly trouble?: object
}

/** What a change set does to one part of the stack. */
export interface PartChange {
  readonly id: AwsGroupId
  readonly name: string
  readonly added: number
  readonly changed: number
  readonly replaced: number
  readonly removed: number
}

/** A change set by part, in the order the parts are told, parts it leaves alone left out. */
export function changesByPart(changes: readonly AwsChange[]): readonly PartChange[] {
  return awsGroups.flatMap(({ id, name }) => {
    const own = changes.filter((change) => groupOf(change.logicalId) === id)
    if (own.length === 0) return []
    const count = (wanted: (change: AwsChange) => boolean) => own.filter(wanted).length
    return [
      {
        id,
        name,
        added: count((change) => change.action === "add"),
        changed: count((change) => change.action === "modify" && !change.replaces),
        replaced: count((change) => change.action === "modify" && change.replaces),
        removed: count((change) => change.action === "remove"),
      },
    ]
  })
}

function counted(count: number, word: string): string | undefined {
  if (count === 0) return undefined
  return `${count} ${count === 1 ? "resource" : "resources"} ${word}`
}

/** "3 resources added, 1 resource replaced": what happens to a part, in words. */
export function partChangeWords(change: PartChange): string {
  return [
    counted(change.added, "added"),
    counted(change.changed, "changed"),
    counted(change.replaced, "replaced"),
    counted(change.removed, "removed"),
  ]
    .filter((words) => words !== undefined)
    .join(", ")
}

/** "Database, Files and Keys": the parts a change set leaves as they are. */
export function untouchedParts(changes: readonly AwsChange[]): string {
  const touched = new Set(changes.map((change) => groupOf(change.logicalId)))
  const names = awsGroups
    .filter(({ id }) => id !== "other" && !touched.has(id))
    .map(({ name }) => name)
  const last = names.pop()
  if (last === undefined) return ""
  return names.length === 0 ? last : `${names.join(", ")} and ${last}`
}

/**
 * Whether a change set deletes or replaces anything the stack has. A list
 * that was cut short answers only for what it holds: a removal in it is a
 * yes, none in it is not known.
 */
export function takesAway(
  changes: readonly AwsChange[],
  truncated: boolean,
): "yes" | "no" | "unknown" {
  if (changes.some((change) => change.action === "remove" || change.replaces))
    return "yes"
  return truncated ? "unknown" : "no"
}

export function reviewWords(changes: readonly AwsChange[], truncated: boolean): string {
  switch (takesAway(changes, truncated)) {
    case "yes":
      return truncated
        ? "The update changes more than fits here, and some parts are replaced or removed: read them, and the rest in the AWS console, before you go on."
        : "This is everything the update changes in your account. Some parts are replaced or removed: read them before you go on."
    case "unknown":
      return "The update changes more than fits here, so Nessa cannot say whether anything is deleted or replaced. Read the whole change set in the AWS console before you go on."
    case "no":
      return "This is everything the update changes in your account. Nothing is deleted or replaced."
  }
}

/** The page a setup shows. `profiles`: no setup is open. */
export type AwsPage =
  | "profiles"
  | "looking"
  | "foreign"
  | "create"
  | "update"
  | "review"
  | "working"
  | "ready"
  | "undone"
  | "removable"
  | "removing"
  | "not-serving"

export function awsPage(view: AwsSetupView | undefined): AwsPage {
  if (!view) return "profiles"
  switch (view.step) {
    case "looking":
      return "looking"
    case "foreign":
      return "foreign"
    case "offering":
    case "planning":
      return view.offer === "update" ? "update" : "create"
    case "shown":
      return view.offer === "update" ? "review" : "create"
    case "executing":
    case "following":
    case "protecting":
    case "verifying":
      return "working"
    case "removable":
      return "removable"
    case "removing":
      return "removing"
    case "ready":
      return "ready"
    case "undone":
      return "undone"
    case "notServing":
      return "not-serving"
  }
}

/**
 * Whether the gateway stopped in the middle of a step: the step is one it
 * works on, and it says what went wrong. Nothing more happens until the
 * admin looks again or leaves.
 */
export function awsStopped(view: AwsSetupView | undefined): boolean {
  return view?.trouble !== undefined && working(view)
}

/** Whether the gateway is still working on the step, so the page reads it again. */
export function awsMoving(view: AwsSetupView | undefined): boolean {
  return view !== undefined && view.trouble === undefined && working(view)
}

function working(view: AwsSetupView): boolean {
  switch (view.step) {
    case "looking":
    case "planning":
    case "executing":
    case "following":
    case "protecting":
    case "verifying":
    case "removing":
      return true
    default:
      return false
  }
}

export interface AwsTile {
  readonly said: string
  readonly status: "online" | "offline" | "ready"
  readonly kind: string
}

export function awsTile(
  view: AwsSetupView & { readonly profile: string; readonly region: string },
): AwsTile {
  const kind = `${view.profile} · ${view.region}`
  if (awsStopped(view)) return { said: "Stopped", status: "offline", kind }
  if (awsMoving(view))
    return {
      said: view.step === "removing" ? "Removing" : "Setting up",
      status: "online",
      kind,
    }
  if (view.step === "ready") return { said: "Ready", status: "ready", kind }
  if (view.step === "notServing")
    return { said: "Not answering", status: "offline", kind }
  return { said: "Waiting for you", status: "offline", kind }
}

export function workWords(
  view: AwsSetupView,
  progress: { readonly undoing: boolean; readonly left: boolean },
): { readonly title: string; readonly says: string } {
  const { offer } = view
  if (awsStopped(view))
    return {
      title: offer === "update" ? "The update stopped" : "The setup stopped",
      says: "Nessa stopped where it was. AWS keeps whatever it had started. Look again to see where the account stands.",
    }
  if (view.step === "undone" || progress.undoing) {
    const over = view.step === "undone"
    if (offer === "create")
      return {
        title: "Nessa wasn’t created",
        says: !over
          ? "AWS is removing what it had made."
          : progress.left
            ? "AWS removed what it had made, except what is named here."
            : "AWS removed what it had made.",
      }
    return {
      title: offer === "update" ? "The update didn’t finish" : "The change didn’t finish",
      says: !over
        ? "AWS is putting everything back as it was."
        : progress.left
          ? "AWS put everything back as it was, except what is named here."
          : "AWS put everything back as it was.",
    }
  }
  const applied = view.step === "protecting" || view.step === "verifying"
  if (offer === undefined)
    return applied
      ? { title: "Checking Nessa", says: "Waiting for the gateway to answer." }
      : {
          title: "AWS is changing Nessa",
          says: "You can leave this page, and it keeps going.",
        }
  const title =
    offer === "update" ? `Updating Nessa to ${view.release}` : "Creating Nessa in AWS"
  if (applied) return { title, says: "AWS is done. Waiting for the gateway to answer." }
  return {
    title,
    says:
      offer === "update"
        ? "You can leave this page, and it keeps going."
        : "This takes about half an hour. You can leave this page, and it keeps going.",
  }
}

/** The profiles the gateway read, and whether that is all of them. */
export interface AwsProfileList<P extends AwsProfile = AwsProfile> {
  readonly items: readonly P[]
  readonly truncated: boolean
}

/**
 * The profile a setup begins with. A list that was cut short holds only its
 * start, so a name can be typed and outranks the one picked; `listed` is
 * absent for a name the list does not hold. A whole list takes no typed name.
 */
export function profileToBegin<P extends AwsProfile>(
  list: AwsProfileList<P>,
  chosen: string | undefined,
  typed: string,
): { readonly name: string; readonly listed?: P } | undefined {
  const named = list.truncated ? typed.trim() : ""
  const name = named === "" ? chosen : named
  if (name === undefined) return undefined
  const listed = list.items.find((profile) => profile.name === name)
  if (listed) return { name, listed }
  return named === "" ? undefined : { name }
}

/**
 * Whether `next` is the later of two answers about the setup. Answers carry
 * the order they were asked in: one asked before the answer already shown is
 * dropped, however late it arrives.
 */
export function laterAnswer(shown: number, asked: number): boolean {
  return asked > shown
}

/**
 * Something the page asks the gateway for. Not asked or not answered yet,
 * asked and not answered (`refusal` is the gateway's code when it gave one),
 * or known. No answer is never read as an empty one.
 */
export type Read<T> =
  | { readonly state: "unread" }
  | { readonly state: "failed"; readonly refusal?: string }
  | { readonly state: "known"; readonly value: T }

export const unread = { state: "unread" } as const

/** "team.example.com": the name in an https origin, or the text as given when it is none. */
export function hostOf(origin: string): string {
  try {
    return new URL(origin).host || origin
  } catch {
    return origin
  }
}

export interface AwsServedView {
  readonly origin?: string
  readonly pointAt?: string
  readonly recorded?: boolean
}

export function pointWords(
  served: AwsServedView,
  when: "waiting" | "unanswered",
): string | undefined {
  if (served.pointAt === undefined) return undefined
  const name = served.origin === undefined ? "the gateway’s name" : hostOf(served.origin)
  if (!served.recorded)
    return `Nessa made no DNS record for ${name}. Point it at ${served.pointAt} where you keep its DNS.`
  return when === "unanswered"
    ? `Nessa added a record for ${name} in Route 53. If its DNS is kept somewhere else, point it at ${served.pointAt} there.`
    : undefined
}

export function awsNamed(view: AwsSetupView): boolean {
  switch (view.step) {
    case "protecting":
    case "verifying":
    case "ready":
    case "notServing":
      return true
    default:
      return awsPage(view) === "update"
  }
}

export interface AwsFormFields {
  readonly gatewayAddress: string
  readonly adminEmail: string
}

export function formToSend<S extends AwsSizes>(
  fields: AwsFormFields,
  sizes: S | undefined,
):
  | { readonly gatewayAddress: string; readonly adminEmail: string; readonly sizes: S }
  | undefined {
  const gatewayAddress = fields.gatewayAddress.trim().toLowerCase()
  const adminEmail = fields.adminEmail.trim()
  if (gatewayAddress === "" || adminEmail === "" || sizes === undefined) return undefined
  return { gatewayAddress, adminEmail, sizes }
}
