export type RentingCloudId = "modal" | "lambda"

export interface RentingAccount {
  readonly connected: boolean
  readonly endsMachinesItself: boolean
  readonly sweepProblem?: string
}

export interface RunningGroup {
  readonly machines: number
  readonly ready: boolean
  readonly endsAtSeconds: number
}

export interface Provider {
  readonly id: RentingCloudId | "boat"
  readonly name: string
}

export interface RentingCloud extends Provider {
  readonly id: RentingCloudId
  readonly keyId?: string
  readonly key: string
  readonly keyIdHint?: string
  readonly keyHint: string
  readonly keysPage: string
}

const clouds: { readonly [id in RentingCloudId]: RentingCloud & { readonly id: id } } = {
  modal: {
    id: "modal",
    name: "Modal",
    keyId: "Token ID",
    key: "Token secret",
    keyIdHint: "ak-…",
    keyHint: "as-…",
    keysPage: "https://modal.com/settings/tokens",
  },
  lambda: {
    id: "lambda",
    name: "Lambda",
    key: "API key",
    keyHint: "Paste your key",
    keysPage: "https://cloud.lambda.com/user/api-keys",
  },
}

export const boatMachines: Provider = { id: "boat", name: "Boat" }

export const rentingClouds: readonly RentingCloud[] = Object.values(clouds)

export function rentingCloud(id: RentingCloudId): RentingCloud {
  return clouds[id]
}

type Words = (name: string, reason: string | undefined) => string

const LONGEST_REASON = 160

function because(sentence: string, reason: string | undefined): string {
  const said = reason?.trim()
  if (!said) return `${sentence}.`
  const short =
    said.length > LONGEST_REASON ? `${said.slice(0, LONGEST_REASON).trimEnd()}…` : said
  return `${sentence} (${short}).`
}

const notAManager = () => "Only someone who manages this gateway can use this."

const refusals = {
  compute_key_refused: (name) => `${name} refused this key.`,
  compute_account_refused: (name, reason) =>
    because(`${name} refused this account`, reason),
  compute_already_connected: (name) =>
    `${name} is already connected. Disconnect it first.`,
  compute_in_use: (name) =>
    `Machines still run at ${name}, or something else is starting or stopping there. Stop them first, or try again in a moment.`,
  compute_not_connected: (name) => `${name} is not connected.`,
  compute_not_configured: (name) => `This gateway can’t use ${name}.`,
  compute_quota: (name) => `This account is at its limit at ${name}.`,
  compute_no_room: (name) => `${name} has no room now.`,
  compute_shape_not_offered: (name) => `${name} has no such machine.`,
  compute_out_of_bounds: (name) => `That is more than ${name} allows.`,
  compute_group_differs: () => "That name is in use for other machines.",
  compute_job_differs: () => "That name is in use for another job.",
  compute_not_found: (name) => `That is no longer at ${name}.`,
  compute_unavailable: (name, reason) => because(`${name} couldn’t be asked`, reason),
  compute_uncertain: (name, reason) =>
    because(`${name} didn’t confirm it, so try again`, reason),
  compute_rejected: (name, reason) => because(`${name} said no`, reason),
  compute_left_running: (name) => `Machines may still run at ${name} and cost money.`,
  compute_unrecorded: () => "Nessa couldn’t write its record of this.",
  compute_storage_unavailable: () => "Nessa’s vault couldn’t be used. Try again.",
  vault_locked: () => "Unlock Nessa first.",
  not_allowed: notAManager,
  not_signed_in: notAManager,
  invalid_request: (name) => `That isn’t a ${name} key.`,
  too_large: () => "The answer was too large to show.",
  busy: () => "Nessa is busy. Try again.",
  unavailable: () => "Nessa is busy. Try again.",
} satisfies Record<string, Words>

export type RentRefusal = keyof typeof refusals

export interface Refused {
  readonly refusal?: RentRefusal
  readonly reason?: string
}

const NO_ANSWER = "Nessa didn’t answer. Try again."

export function refusedWords(cloud: Provider, { refusal, reason }: Refused): string {
  if (refusal === undefined) return NO_ANSWER
  const words: Words = refusals[refusal]
  return words(cloud.name, reason)
}

export function providerWontSay({ refusal }: Refused): boolean {
  return refusal === "compute_key_refused" || refusal === "compute_account_refused"
}

export function leaveWords(cloud: RentingCloud, { refusal }: Refused): string {
  const what = refusal === "compute_account_refused" ? "this account" : "the saved key"
  return `${cloud.name} refuses ${what}, so Nessa can’t see whether machines still run there and cost money.`
}

export const lookingWords = "Looking for running machines…"

export const overrunWarning =
  "Nessa stops each machine when its time is up, but only while Nessa is on and unlocked. If it is off, asleep or locked, the machine keeps running and costs money."

const overrunReminder =
  "While Nessa is off, asleep or locked, machines run past their time and cost money."

export function accountWords(cloud: RentingCloud, account: RentingAccount): string {
  if (!account.connected) return "Not connected"
  const said = account.endsMachinesItself ? "Connected" : `Connected. ${overrunReminder}`
  return account.sweepProblem === undefined
    ? said
    : `${said} Nessa’s last check for machines whose time is up failed, so look at ${cloud.name} too.`
}

const plural = (count: number, one: string) => `${count} ${one}${count === 1 ? "" : "s"}`

export function timeLeft(endsAt: number, nowMs: number): string {
  const minutes = Math.ceil((endsAt * 1000 - nowMs) / 60_000)
  if (minutes <= 0) return "time is up"
  if (minutes < 60) return `${minutes} min left`
  const hours = Math.floor(minutes / 60)
  if (hours < 48) {
    const rest = minutes % 60
    return rest === 0 ? `${hours} h left` : `${hours} h ${rest} min left`
  }
  return `${Math.floor(hours / 24)} days left`
}

export function groupWords(cloud: Provider, group: RunningGroup, nowMs: number): string {
  return [
    cloud.name,
    plural(group.machines, "machine"),
    ...(group.ready ? [] : ["not ready"]),
    timeLeft(group.endsAtSeconds, nowMs),
  ].join(" · ")
}

export const stopWords = ({ machines }: RunningGroup) =>
  `Everything on its ${plural(machines, "machine")} is lost.`

const STOP_SHOWS_MS = 5 * 60_000

export interface Stopped {
  readonly endsAt: number
  readonly atMs: number
}

export function stillStopping(
  group: RunningGroup,
  stopped: Stopped | undefined,
  nowMs: number,
): boolean {
  return stopped?.endsAt === group.endsAtSeconds && nowMs - stopped.atMs < STOP_SHOWS_MS
}
