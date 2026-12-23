export type RentingCloudId = "modal" | "lambda"

export interface RentingAccount {
  readonly connected: boolean
  readonly endsMachinesItself: boolean
  readonly sweepProblem?: string
}

export interface RunningGroup {
  readonly machines: number
  readonly ready: boolean
  readonly endsAt: number
}

export interface RentingCloud {
  readonly id: RentingCloudId
  readonly name: string
  readonly keyId?: string
  readonly key: string
  readonly keysPage: string
}

const clouds: { readonly [id in RentingCloudId]: RentingCloud & { readonly id: id } } = {
  modal: {
    id: "modal",
    name: "Modal",
    keyId: "Token ID",
    key: "Token secret",
    keysPage: "https://modal.com/settings/tokens",
  },
  lambda: {
    id: "lambda",
    name: "Lambda",
    key: "API key",
    keysPage: "https://cloud.lambda.com/user/api-keys",
  },
}

export const rentingClouds: readonly RentingCloud[] = Object.values(clouds)

export function rentingCloud(id: RentingCloudId): RentingCloud {
  return clouds[id]
}

export interface Refused {
  readonly refusal?: string
  readonly reason?: string
}

const LONGEST_REASON = 160

function because(sentence: string, reason: string | undefined): string {
  const said = reason?.trim()
  if (!said) return `${sentence}.`
  const short =
    said.length > LONGEST_REASON ? `${said.slice(0, LONGEST_REASON).trimEnd()}…` : said
  return `${sentence} (${short}).`
}

export function refusedWords(cloud: RentingCloud, { refusal, reason }: Refused): string {
  const { name } = cloud
  switch (refusal) {
    case "compute_key_refused":
      return `${name} refused this key.`
    case "compute_account_refused":
      return because(`${name} refused this account`, reason)
    case "compute_already_connected":
      return `${name} is already connected. Disconnect it first.`
    case "compute_in_use":
      return "Machines are running or starting. Stop them first."
    case "compute_not_connected":
      return `${name} is not connected.`
    case "compute_not_configured":
      return `This gateway can’t use ${name}.`
    case "compute_unavailable":
      return because(`${name} couldn’t be asked`, reason)
    case "compute_uncertain":
      return because(`${name} didn’t confirm it. Try again`, reason)
    case "compute_rejected":
      return because(`${name} said no`, reason)
    case "compute_unrecorded":
      return "Nessa couldn’t write its record of this. Try again."
    case "compute_storage_unavailable":
      return "Nessa’s vault couldn’t be changed. Try again."
    case "vault_locked":
      return "Unlock Nessa first."
    case "invalid_request":
      return `That isn’t a ${name} key.`
    case "forbidden":
    case "unauthorized":
      return "Only someone who manages this gateway can use this."
    default:
      return `${name} couldn’t be reached. Try again.`
  }
}

export function providerWontSay({ refusal }: Refused): boolean {
  return refusal === "compute_key_refused" || refusal === "compute_account_refused"
}

export const leaveWords = (cloud: RentingCloud) =>
  `${cloud.name} refuses the saved key, so Nessa can’t see whether machines still run there. Disconnect anyway?`

export const overrunWarning =
  "Nessa stops each machine when its time is up, but only while Nessa is on and unlocked. If it is off, asleep or locked, the machine keeps running and costs money."

export function accountWords(cloud: RentingCloud, account: RentingAccount): string {
  if (!account.connected) return "Not connected"
  if (account.sweepProblem !== undefined)
    return `Nessa couldn’t stop machines whose time is up. They may still cost money. Check them at ${cloud.name}.`
  return account.endsMachinesItself ? "Connected" : `Connected. ${overrunWarning}`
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

export function groupWords(
  cloud: RentingCloud,
  group: RunningGroup,
  nowMs: number,
): string {
  return [
    cloud.name,
    plural(group.machines, "machine"),
    ...(group.ready ? [] : ["not ready"]),
    timeLeft(group.endsAt, nowMs),
  ].join(" · ")
}

export const stopWords = (group: RunningGroup) =>
  `Stop ${plural(group.machines, "machine")}? Everything on ${group.machines === 1 ? "it" : "them"} is lost.`
