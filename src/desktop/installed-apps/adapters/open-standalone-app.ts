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
const owedRunning = new Set<string>()

async function runsNow(appId: string): Promise<boolean> {
  const running = (await runningInstalledApps()).includes(appId)
  if (running) owedRunning.add(appId)
  return running
}

export async function stopStandaloneApp(appId: string): Promise<void> {
  owedRunning.delete(appId)
  await stopInstalledApp(appId)
}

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
  if (issued) await handInstalledAppCredential(appId, issued.credential, issued.expiresAt)
  const running = await runsNow(appId)
  if (!owedRunning.has(appId)) return
  if (issued && running) await stopInstalledApp(appId)
  if (issued || !running) await openInstalledApp(appId, pkg, digest)
  owedRunning.delete(appId)
}

export async function replaceAppCredential(
  gateway: Pick<InstalledAppsGateway, "read" | "issueCredential">,
  appId: string,
  requestId: () => string,
): Promise<boolean> {
  try {
    if (!(await appMayRun(appId))) return true
    await runsNow(appId)
    const { package: pkg, review } = await gateway.read(appId)
    if (appSignsIn(review))
      await handAppCredential(gateway, appId, pkg, review.digest, requestId)
    return true
  } catch {
    return false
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
  owedRunning.delete(appId)
}
