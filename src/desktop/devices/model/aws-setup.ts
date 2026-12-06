/**
 * The AWS setup's words: what `cloud.aws.*` says of the open setup, read
 * into the page that shows it (`docs/state/services/gateway/aws-team-gateway-setup.md`).
 * The gateway owns the setup and every step of it; this only says which page
 * a view is, which of two answers is the later one, and how a change set
 * reads. Pure.
 */

/** One resource a change set touches, as far as the page reads it. */
export interface AwsChange {
  readonly kind: string
  readonly action: "add" | "modify" | "remove"
  readonly replaces: boolean
}

/** An AWS profile on the gateway's computer, as far as the page reads it. */
export interface AwsProfile {
  readonly name: string
  readonly region?: string
  readonly kind: "keys" | "singleSignOn" | "assumedRole" | "process" | "other"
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

/** What the stack is made of, as the admin is told before creating it. */
export const awsParts = [
  {
    id: "network",
    name: "Network",
    detail: "A private network. Sandboxes have no public address.",
  },
  {
    id: "gateway",
    name: "Gateway",
    detail: "One small EC2 instance with its own role, allowed only what it needs.",
  },
  {
    id: "database",
    name: "Database",
    detail: "Postgres on RDS, encrypted, backed up every day.",
  },
  {
    id: "files",
    name: "Files",
    detail: "One private S3 bucket, versioned and encrypted.",
  },
  { id: "keys", name: "Keys", detail: "KMS keys for the team’s secrets." },
  {
    id: "sandboxes",
    name: "Sandboxes",
    detail:
      "One EC2 instance per team chat, started when needed. They hold no AWS access.",
  },
  { id: "sign-in", name: "Sign-in", detail: "An Amazon Cognito user pool. Invite only." },
  { id: "audit", name: "Audit", detail: "A CloudTrail trail and a budget alarm." },
] as const

export type AwsPartId = (typeof awsParts)[number]["id"] | "other"

const partOfService: Readonly<Record<string, AwsPartId>> = {
  "AWS::RDS": "database",
  "AWS::SecretsManager": "database",
  "AWS::S3": "files",
  "AWS::KMS": "keys",
  "AWS::Cognito": "sign-in",
  "AWS::CloudTrail": "audit",
  "AWS::Budgets": "audit",
  "AWS::IAM": "gateway",
  "AWS::Route53": "network",
  "AWS::EC2": "network",
}

const partOfKind: Readonly<Record<string, AwsPartId>> = {
  "AWS::EC2::Instance": "gateway",
  "AWS::EC2::LaunchTemplate": "sandboxes",
}

/** The part of the stack a CloudFormation resource type belongs to. */
export function partOf(kind: string): AwsPartId {
  const service = kind.split("::").slice(0, 2).join("::")
  if (Object.hasOwn(partOfKind, kind)) return partOfKind[kind] ?? "other"
  if (Object.hasOwn(partOfService, service)) return partOfService[service] ?? "other"
  return "other"
}

/** What a change set does to one part of the stack. */
export interface PartChange {
  readonly id: AwsPartId
  readonly name: string
  readonly added: number
  readonly changed: number
  readonly replaced: number
  readonly removed: number
}

/** A change set by part, in the order the parts are told, parts it leaves alone left out. */
export function changesByPart(changes: readonly AwsChange[]): readonly PartChange[] {
  const named = [...awsParts, { id: "other", name: "Everything else" } as const]
  return named.flatMap(({ id, name }) => {
    const own = changes.filter((change) => partOf(change.kind) === id)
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
  const touched = new Set(changes.map((change) => partOf(change.kind)))
  const names = awsParts.filter((part) => !touched.has(part.id)).map((part) => part.name)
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

/** The sentence over a change set, saying only what the list it has can hold up. */
export function reviewWords(
  offer: "create" | "update",
  changes: readonly AwsChange[],
  truncated: boolean,
): string {
  if (offer === "create")
    return truncated
      ? "AWS will create more than fits here: the list below is its start. Nothing that is already in the account is touched."
      : "This is everything AWS will create. Nothing that is already in the account is touched."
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
      return "review"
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

/** How an open setup reads on the Devices list: a word, a dot, and whose account. */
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

export type WorkState = "done" | "working" | "waiting"

export interface WorkRow {
  readonly id: "apply" | "protect" | "verify"
  readonly name: string
  readonly detail: string
  readonly state: WorkState
}

const workOrder = ["apply", "protect", "verify"] as const

/** The rows of the page that follows a change set being applied. */
export function workRows(view: AwsSetupView): readonly WorkRow[] {
  const at = view.step === "verifying" ? 2 : view.step === "protecting" ? 1 : 0
  const words = {
    apply: {
      name: "Stack",
      detail:
        at > 0
          ? "AWS applied the changes."
          : view.step === "executing"
            ? "Asking AWS to apply the changes."
            : "AWS is applying the changes. A first setup takes about fifteen minutes.",
    },
    protect: {
      name: "Protection",
      detail: "Deleting the stack by accident is turned off.",
    },
    verify: {
      name: "Gateway",
      detail: `Waiting for the gateway to answer on Nessa ${view.release}.`,
    },
  } as const
  const stopped = awsStopped(view)
  const halted = {
    apply: "Nessa stopped while AWS was applying the changes.",
    protect: "Nessa stopped before it knew deleting the stack was turned off.",
    verify: `Nessa stopped before the gateway answered on Nessa ${view.release}.`,
  } as const
  return workOrder.map((id, index) => ({
    id,
    name: words[id].name,
    detail: stopped && index === at ? halted[id] : words[id].detail,
    state: index < at ? "done" : index === at ? "working" : "waiting",
  }))
}

const kindWords: Readonly<Record<AwsProfile["kind"], string>> = {
  keys: "access keys",
  singleSignOn: "signs in with SSO",
  assumedRole: "assumes a role",
  process: "keys from a command",
  other: "another way of signing in",
}

/** The profiles the gateway read, and whether that is all of them. */
export interface AwsProfileList<P extends AwsProfile = AwsProfile> {
  readonly profiles: readonly P[]
  readonly whole: boolean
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
  const named = list.whole ? "" : typed.trim()
  const name = named === "" ? chosen : named
  if (name === undefined) return undefined
  const listed = list.profiles.find((profile) => profile.name === name)
  if (listed) return { name, listed }
  return named === "" ? undefined : { name }
}

/** "us-west-2 · signs in with SSO": a profile's line under its name. */
export function profileDetail(profile: AwsProfile): string {
  const kind = Object.hasOwn(kindWords, profile.kind)
    ? kindWords[profile.kind]
    : kindWords.other
  return `${profile.region ?? "No region set"} · ${kind}`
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

/** Where the gateway answers, and the address its name still has to be pointed at. */
export interface AwsServedView {
  readonly origin?: string
  readonly pointAt?: string
}

/**
 * What the person has to do about the name, or `undefined` when the stack
 * made its record or names no address to point at.
 */
export function pointWords(served: AwsServedView): string | undefined {
  if (served.pointAt === undefined) return undefined
  const name = served.origin === undefined ? "the gateway’s name" : hostOf(served.origin)
  return `Nessa made no DNS record for ${name}. Point it at ${served.pointAt} where you keep its DNS.`
}

/** Whether the stack has settled far enough to say where the gateway answers. */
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

/**
 * The form as it is sent, or `undefined` while a needed field is empty. The
 * stack's own parameter rules judge what is typed: AWS refuses a value they
 * do not admit, and the setup says so in AWS's words.
 */
export function formToSend(
  fields: AwsFormFields,
): { gatewayAddress: string; adminEmail: string } | undefined {
  const gatewayAddress = fields.gatewayAddress.trim().toLowerCase()
  const adminEmail = fields.adminEmail.trim()
  if (gatewayAddress === "" || adminEmail === "") return undefined
  return { gatewayAddress, adminEmail }
}
