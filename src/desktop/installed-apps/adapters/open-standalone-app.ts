import { NessaRpcError, type AppReview } from "@nessa/client"
import {
  handInstalledAppCredential,
  installedAppGrants,
  installedAppHasCredential,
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
): Promise<void> {
  const mine = (handing.get(appId) ?? Promise.resolve()).then(() =>
    issueAndHand(gateway, appId, pkg, digest, requestId),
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
  if ((await runningInstalledApps()).includes(appId)) {
    await stopInstalledApp(appId)
    await openInstalledApp(appId, pkg, digest)
  }
}

export async function replaceKeptCredential(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
): Promise<void> {
  if (!(await installedAppHasCredential(appId))) return
  const { package: pkg, review } = await gateway.read(appId)
  await handAppCredential(gateway, appId, pkg, review.digest, requestId)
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
