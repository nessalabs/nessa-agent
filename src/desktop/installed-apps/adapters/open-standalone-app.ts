import { NessaRpcError, type AppReview } from "@nessa/client"
import {
  handInstalledAppCredential,
  installedAppGrants,
  openInstalledApp,
  placeInstalledApp,
  runningInstalledApps,
  stopInstalledApp,
  type HostAppPackage,
} from "../../../host"
import type { InstalledAppsGateway } from "./installed-apps-gateway"

export function appSignsIn(review: AppReview): boolean {
  return review.server !== undefined && review.requestedCapabilities.length > 0
}

export async function appMayRun(appId: string): Promise<boolean> {
  return (await installedAppGrants(appId)).granted.includes("localCode")
}

const handing = new Map<string, Promise<unknown>>()

export function handAppCredential(
  gateway: Pick<InstalledAppsGateway, "issueCredential">,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
  reopen = false,
): Promise<void> {
  const mine = (handing.get(appId) ?? Promise.resolve()).then(() =>
    issueAndHand(gateway, appId, pkg, digest, requestId, reopen),
  )
  const settled = mine
    .catch(() => undefined)
    .then(() => {
      if (handing.get(appId) === settled) handing.delete(appId)
    })
  handing.set(appId, settled)
  return mine
}

async function issueAndHand(
  gateway: Pick<InstalledAppsGateway, "issueCredential">,
  appId: string,
  pkg: HostAppPackage,
  digest: string,
  requestId: () => string,
  reopen: boolean,
): Promise<void> {
  const issued = await gateway
    .issueCredential(appId, requestId())
    .catch((cause: unknown) => {
      if (cause instanceof NessaRpcError && cause.code === "app_requests_nothing")
        return undefined
      throw cause
    })
  if (issued === undefined) return
  await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
  if (reopen || (await runningInstalledApps()).includes(appId)) {
    await stopInstalledApp(appId)
    await openInstalledApp(appId, pkg, digest)
  }
}

export interface SignInReplaced {
  readonly signedIn: boolean
  readonly wasRunning: boolean
}

export async function replaceAppCredential(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
  reopen: boolean,
): Promise<SignInReplaced> {
  let wasRunning = reopen
  try {
    if (!(await appMayRun(appId))) return { signedIn: true, wasRunning }
    wasRunning ||= (await runningInstalledApps()).includes(appId)
    const { package: pkg, review } = await gateway.read(appId)
    if (appSignsIn(review))
      await handAppCredential(gateway, appId, pkg, review.digest, requestId, wasRunning)
    return { signedIn: true, wasRunning }
  } catch {
    return { signedIn: false, wasRunning }
  }
}

export async function openStandaloneApp(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
): Promise<void> {
  const { package: pkg, review } = await gateway.read(appId)
  await placeInstalledApp(appId, pkg, review.digest)
  if (
    appSignsIn(review) &&
    (await appMayRun(appId)) &&
    !(await runningInstalledApps()).includes(appId)
  ) {
    await handAppCredential(gateway, appId, pkg, review.digest, requestId)
  }
  await openInstalledApp(appId, pkg, review.digest)
}
