import type {
  Agent37Status,
  BoatSignInState,
  BoatStatus,
  CloudBoxSummary,
  DevicesListResult,
  NessaCloudHooksListResult,
  NessaCloudSignInState,
  NessaCloudStatus,
} from "../../generated/product.js"

export function webAddress(address: string): boolean {
  const parsed = URL.canParse(address) ? new URL(address) : null
  return parsed?.protocol === "https:" || parsed?.protocol === "http:"
}

export function devicesList({ hub }: DevicesListResult): void {
  if (
    hub &&
    (hub.memoryUsedBytes > hub.memoryTotalBytes ||
      hub.diskUsedBytes > hub.diskTotalBytes ||
      (hub.disks ?? []).some((disk) => disk.usedBytes > disk.totalBytes))
  )
    throw new TypeError("Invalid devices list")
}

function boatSignIn(signIn: BoatSignInState): boolean {
  if (signIn.state === "failed") return Boolean(signIn.cause) && signIn.url === undefined
  return signIn.cause === undefined && webAddress(signIn.url ?? "")
}

export function boatStatus(status: BoatStatus): void {
  const connected = status.state === "connected"
  if (
    connected !== Boolean(status.environment) ||
    connected !== Boolean(status.image) ||
    status.login === "" ||
    (!connected && (status.via !== undefined || status.login !== undefined)) ||
    (status.login !== undefined && status.via !== "signIn") ||
    (status.signIn !== undefined && !boatSignIn(status.signIn))
  )
    throw new TypeError("Invalid Boat status")
}

export function agent37Status(status: Agent37Status): void {
  if ((status.state === "connected") !== (status.template !== undefined))
    throw new TypeError("Invalid Agent37 status")
}

export function namedFields(item: object, fields: readonly string[]): void {
  for (const field of fields)
    if (Reflect.get(item, field) === "")
      throw new TypeError(`Invalid cloud box field: ${field}`)
}

export function cloudBox(box: CloudBoxSummary): void {
  namedFields(box, ["boxId", "name"])
  if (
    (box.state === "running" && (box.machine === undefined || box.url === undefined)) ||
    (box.refusedFor !== undefined) !== (box.state === "refused")
  )
    throw new TypeError("Invalid cloud box")
}

function cloudSignIn(signIn: NessaCloudSignInState): boolean {
  if (signIn.state === "failed")
    return (
      Boolean(signIn.cause) && signIn.url === undefined && signIn.provider === undefined
    )
  if (signIn.cause !== undefined || signIn.runId !== undefined) return false
  return signIn.url === undefined || webAddress(signIn.url)
}

export function nessaCloudStatus(status: NessaCloudStatus): void {
  if (
    (status.state === "connected") !== (status.account !== undefined) ||
    (status.state === "locked" && status.signIn !== undefined) ||
    (status.signIn !== undefined && !cloudSignIn(status.signIn))
  )
    throw new TypeError("Invalid Nessa Cloud status")
}

export function nessaCloudHooks(list: NessaCloudHooksListResult): void {
  if (
    (list.state !== "connected" && list.hooks.length > 0) ||
    (list.state !== "connected" && list.streamState !== "idle") ||
    list.hooks.some((hook) => !webAddress(hook.url))
  )
    throw new TypeError("Invalid Nessa Cloud webhooks list")
}
